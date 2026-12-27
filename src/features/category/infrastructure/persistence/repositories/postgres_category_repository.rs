use async_trait::async_trait;
use diesel::prelude::*;
use diesel_async::{AsyncConnection, RunQueryDsl};
use thiserror::Error;

use crate::{
    features::category::{
        application::ports::{CategoryRepository, CategoryRepositoryError},
        domain::{Category, CategoryId, CategorySlug, CategorySort},
        infrastructure::persistence::{
            mapping::{
                map_category_row, map_delete_error, map_diesel_error, map_pool_error,
                map_tree_rows_to_categories,
            },
            models::{CategoryRow, CategoryTreeRow, NewCategoryRow},
            repositories::category_queries,
        },
    },
    schema::categories,
    shared::database::DbPool,
};

pub struct PostgresCategoryRepository {
    pool: DbPool,
}

impl PostgresCategoryRepository {
    pub fn new(pool: DbPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl CategoryRepository for PostgresCategoryRepository {
    async fn insert(&self, category: Category) -> Result<Category, CategoryRepositoryError> {
        let mut connection = self.pool.get().await.map_err(map_pool_error)?;

        let result = connection
            .transaction::<Category, TransactionError, _>(async |conn| {
                // 1. Acquire hierarchy lock.
                category_queries::acquire_hierarchy_lock(conn).await?;

                let parent_id = category.parent_id().map(|id| id.value());

                // 2. Ensure parent exists.
                if let Some(parent_id) = parent_id {
                    category_queries::ensure_parent_exists(conn, parent_id)
                        .await
                        .map_err(TransactionError::from)?;
                }

                // 3. Normalize existing siblings.
                category_queries::normalize_level_sort(conn, parent_id)
                    .await
                    .map_err(TransactionError::from)?;

                // 4. Calculate next sibling sort.
                let max_sort = category_queries::max_sort_in_level(conn, parent_id)
                    .await
                    .map_err(TransactionError::from)?;

                let next_sort = max_sort.unwrap_or(0).checked_add(1).ok_or_else(|| {
                    CategoryRepositoryError::InvalidStoredData(
                        "Category sort value overflowed".to_string(),
                    )
                })?;

                let mut category = category;
                category.change_sort(next_sort);

                diesel::insert_into(categories::table)
                    .values(NewCategoryRow::from(&category))
                    .execute(conn)
                    .await?;

                // 7. Return created category.
                let row = categories::table
                    .find(category.id().value())
                    .select(CategoryRow::as_select())
                    .first::<CategoryRow>(conn)
                    .await?;

                map_category_row(row).map_err(TransactionError::from)
            })
            .await;

        result.map_err(map_transaction_error)
    }

    async fn find_by_id(
        &self,
        id: CategoryId,
    ) -> Result<Option<Category>, CategoryRepositoryError> {
        let mut connection = self.pool.get().await.map_err(map_pool_error)?;

        let category_row: Option<CategoryRow> = categories::table
            .find(id.value())
            .select(CategoryRow::as_select())
            .first::<CategoryRow>(&mut connection)
            .await
            .optional()
            .map_err(map_diesel_error)?;

        category_row.map(map_category_row).transpose()
    }

    async fn delete(&self, category_id: CategoryId) -> Result<(), CategoryRepositoryError> {
        let mut connection = self.pool.get().await.map_err(map_pool_error)?;

        connection
            .transaction::<(), TransactionError, _>(async |conn| {
                category_queries::acquire_hierarchy_lock(conn).await?;

                category_queries::ensure_category_can_be_deleted(conn, category_id.value())
                    .await
                    .map_err(TransactionError::from)?;

                let parent_id: Option<uuid::Uuid> = categories::table
                    .find(category_id.value())
                    .select(categories::parent_id)
                    .first(conn)
                    .await?;

                diesel::delete(categories::table.find(category_id.value()))
                    .execute(conn)
                    .await
                    .map_err(map_delete_error)
                    .map_err(TransactionError::from)?;

                category_queries::normalize_level_sort(conn, parent_id)
                    .await
                    .map_err(TransactionError::from)?;

                Ok(())
            })
            .await
            .map_err(map_transaction_error)
    }

    async fn find_by_slug(
        &self,
        slug: &CategorySlug,
    ) -> Result<Option<Category>, CategoryRepositoryError> {
        let mut connection = self.pool.get().await.map_err(map_pool_error)?;

        let category_row = categories::table
            .filter(categories::slug.eq(slug.as_str()))
            .select(CategoryRow::as_select())
            .first::<CategoryRow>(&mut connection)
            .await
            .optional()
            .map_err(map_diesel_error)?;

        category_row.map(map_category_row).transpose()
    }

    async fn find_by_parent_id(
        &self,
        parent_id: Option<CategoryId>,
    ) -> Result<Vec<Category>, CategoryRepositoryError> {
        let mut connection = self.pool.get().await.map_err(map_pool_error)?;

        let rows = categories::table
            .filter(
                categories::parent_id
                    .is_not_distinct_from(parent_id.map(|category_id| category_id.value())),
            )
            .select(CategoryRow::as_select())
            .order((
                categories::sort.asc(),
                categories::created_at.asc(),
                categories::id.asc(),
            ))
            .load::<CategoryRow>(&mut connection)
            .await
            .map_err(map_diesel_error)?;

        rows.into_iter().map(map_category_row).collect()
    }

    async fn update(&self, category: Category) -> Result<Category, CategoryRepositoryError> {
        let mut connection = self.pool.get().await.map_err(map_pool_error)?;

        // Optimistic locking, mirroring ProductRepository: the update only
        // applies while the stored row still carries the `updated_at` this
        // aggregate was loaded with.
        let row = diesel::update(
            categories::table
                .find(category.id().value())
                .filter(categories::updated_at.eq(category.updated_at())),
        )
        .set((
            categories::title_fa.eq(category.title_fa().as_str()),
            categories::title_en.eq(category.title_en().as_str()),
            categories::slug.eq(category.slug().as_str()),
            categories::description.eq(category.description()),
            categories::product_type_id.eq(category.product_type_id().map(|id| id.value())),
            categories::updated_at.eq(diesel::dsl::now),
        ))
        .returning(CategoryRow::as_returning())
        .get_result::<CategoryRow>(&mut connection)
        .await
        .optional()
        .map_err(map_diesel_error)?;

        let Some(row) = row else {
            let exists = categories::table
                .find(category.id().value())
                .select(categories::id)
                .first::<uuid::Uuid>(&mut connection)
                .await
                .optional()
                .map_err(map_diesel_error)?
                .is_some();

            return Err(if exists {
                CategoryRepositoryError::Conflict
            } else {
                CategoryRepositoryError::NotFound
            });
        };

        map_category_row(row)
    }

    async fn reorder_category(
        &self,
        category_id: CategoryId,
        new_sort: CategorySort,
    ) -> Result<(), CategoryRepositoryError> {
        let mut connection = self.pool.get().await.map_err(map_pool_error)?;

        connection
            .transaction::<(), TransactionError, _>(async |conn| {
                category_queries::acquire_hierarchy_lock(conn).await?;

                let (parent_id, old_sort): (Option<uuid::Uuid>, i32) = categories::table
                    .find(category_id.value())
                    .select((categories::parent_id, categories::sort))
                    .first::<(Option<uuid::Uuid>, i32)>(conn)
                    .await
                    .map_err(map_diesel_error)
                    .map_err(TransactionError::from)?;

                let sibling_count: i64 = categories::table
                    .filter(categories::parent_id.is_not_distinct_from(parent_id))
                    .count()
                    .get_result(conn)
                    .await?;

                let target_sort = new_sort.value().clamp(1, (sibling_count as i32).max(1));

                if target_sort == old_sort {
                    return Ok(());
                }

                if target_sort > old_sort {
                    diesel::update(
                        categories::table
                            .filter(categories::parent_id.is_not_distinct_from(parent_id))
                            .filter(categories::sort.gt(old_sort))
                            .filter(categories::sort.le(target_sort)),
                    )
                    .set((
                        categories::sort.eq(categories::sort - 1),
                        categories::updated_at.eq(diesel::dsl::now),
                    ))
                    .execute(conn)
                    .await?;
                } else {
                    diesel::update(
                        categories::table
                            .filter(categories::parent_id.is_not_distinct_from(parent_id))
                            .filter(categories::sort.ge(target_sort))
                            .filter(categories::sort.lt(old_sort)),
                    )
                    .set((
                        categories::sort.eq(categories::sort + 1),
                        categories::updated_at.eq(diesel::dsl::now),
                    ))
                    .execute(conn)
                    .await?;
                }

                diesel::update(categories::table.find(category_id.value()))
                    .set((
                        categories::sort.eq(target_sort),
                        categories::updated_at.eq(diesel::dsl::now),
                    ))
                    .execute(conn)
                    .await?;

                Ok(())
            })
            .await
            .map_err(map_transaction_error)
    }

    async fn normalize_siblings_sort(
        &self,
        parent_id: Option<CategoryId>,
    ) -> Result<(), CategoryRepositoryError> {
        let mut connection = self.pool.get().await.map_err(map_pool_error)?;

        connection
            .transaction::<(), TransactionError, _>(async |conn| {
                category_queries::acquire_hierarchy_lock(conn).await?;
                category_queries::normalize_level_sort(conn, parent_id.map(|id| id.value()))
                    .await
                    .map_err(TransactionError::from)?;
                Ok(())
            })
            .await
            .map_err(map_transaction_error)
    }

    async fn move_category_to_parent(
        &self,
        category_id: CategoryId,
        new_parent_id: Option<CategoryId>,
    ) -> Result<Category, CategoryRepositoryError> {
        let mut connection = self.pool.get().await.map_err(map_pool_error)?;

        let result = connection
            .transaction::<Category, TransactionError, _>(async |conn| {
                category_queries::acquire_hierarchy_lock(conn).await?;

                category_queries::ensure_category_exists(conn, category_id.value())
                    .await
                    .map_err(TransactionError::from)?;

                let current_row: CategoryRow = categories::table
                    .find(category_id.value())
                    .select(CategoryRow::as_select())
                    .first::<CategoryRow>(conn)
                    .await?;

                let old_parent_uuid = current_row.parent_id;
                let new_parent_uuid = new_parent_id.map(|id| id.value());

                if old_parent_uuid == new_parent_uuid {
                    return map_category_row(current_row).map_err(TransactionError::from);
                }

                if let Some(parent_id) = new_parent_id.as_ref() {
                    category_queries::ensure_parent_exists(conn, parent_id.value())
                        .await
                        .map_err(TransactionError::from)?;

                    let would_create_cycle =
                        category_queries::is_descendant_of(conn, *parent_id, category_id)
                            .await
                            .map_err(TransactionError::from)?;

                    if would_create_cycle {
                        return Err(CategoryRepositoryError::CircularHierarchy.into());
                    }
                }

                let next_sort = category_queries::max_sort_in_level(conn, new_parent_uuid)
                    .await
                    .map_err(TransactionError::from)?
                    .unwrap_or(0)
                    + 1;

                let updated_row = diesel::update(categories::table.find(category_id.value()))
                    .set((
                        categories::parent_id.eq(new_parent_uuid),
                        categories::sort.eq(next_sort),
                        categories::updated_at.eq(diesel::dsl::now),
                    ))
                    .returning(CategoryRow::as_returning())
                    .get_result::<CategoryRow>(conn)
                    .await?;

                category_queries::normalize_level_sort(conn, old_parent_uuid)
                    .await
                    .map_err(TransactionError::from)?;

                map_category_row(updated_row).map_err(TransactionError::from)
            })
            .await;

        result.map_err(map_transaction_error)
    }

    async fn find_max_sort_by_parent(
        &self,
        parent_id: Option<CategoryId>,
    ) -> Result<Option<i32>, CategoryRepositoryError> {
        let mut connection = self.pool.get().await.map_err(map_pool_error)?;
        category_queries::max_sort_in_level(&mut connection, parent_id.map(|id| id.value())).await
    }

    async fn find_tree_categories(
        &self,
        root_id: Option<CategoryId>,
    ) -> Result<Vec<Category>, CategoryRepositoryError> {
        let mut connection = self.pool.get().await.map_err(map_pool_error)?;
        let root_uuid = root_id.map(|id| id.value());

        let rows: Vec<CategoryTreeRow> = diesel::sql_query(
            r#"
            WITH RECURSIVE category_tree AS (
                SELECT
                    id,
                    title_fa,
                    title_en,
                    slug,
                    description,
                    parent_id,
                    sort,
                    created_at,
                    updated_at,
                    0 AS depth
                FROM categories
                WHERE
                    ($1::UUID IS NULL AND parent_id IS NULL)
                    OR id = $1

                UNION ALL

                SELECT
                    child.id,
                    child.title_fa,
                    child.title_en,
                    child.slug,
                    child.description,
                    child.parent_id,
                    child.sort,
                    child.created_at,
                    child.updated_at,
                    parent.depth + 1 AS depth
                FROM categories AS child
                INNER JOIN category_tree AS parent
                    ON child.parent_id = parent.id
            )
            CYCLE id SET is_cycle USING path

            SELECT
                id,
                title_fa,
                title_en,
                slug,
                description,
                parent_id,
                sort,
                depth,
                is_cycle,
                created_at,
                updated_at
            FROM category_tree
            ORDER BY depth, sort, id
        "#,
        )
        .bind::<diesel::sql_types::Nullable<diesel::sql_types::Uuid>, _>(root_uuid)
        .load::<CategoryTreeRow>(&mut connection)
        .await
        .map_err(map_diesel_error)?;

        if rows.iter().any(|row| row.is_cycle) {
            return Err(CategoryRepositoryError::CorruptedHierarchy);
        }

        if let Some(root_id) = root_id {
            let root_exists = rows.iter().any(|row| row.id == root_id.value());

            if !root_exists {
                return Err(CategoryRepositoryError::NotFound);
            }
        }

        map_tree_rows_to_categories(rows)
    }
}

#[derive(Debug, Error)]
enum TransactionError {
    #[error(transparent)]
    Repository(#[from] CategoryRepositoryError),

    #[error(transparent)]
    Database(#[from] diesel::result::Error),
}

fn map_transaction_error(error: TransactionError) -> CategoryRepositoryError {
    match error {
        TransactionError::Repository(error) => error,
        TransactionError::Database(error) => map_diesel_error(error),
    }
}

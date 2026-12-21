use async_trait::async_trait;
use chrono::Utc;
use diesel::prelude::*;
use diesel_async::{AsyncConnection, AsyncPgConnection, RunQueryDsl};
use uuid::Uuid;

use crate::{
    features::product::{
        application::ports::{ProductRepository, ProductRepositoryError},
        domain::{Product, ProductId, ProductSlug},
        infrastructure::persistence::{
            mapping::{
                map_diesel_error, map_pool_error, map_product_attribute_value_rows,
                map_product_row, map_product_rows,
            },
            models::{
                NewProductAttributeValueRow, NewProductRow, ProductAttributeValueRow, ProductRow,
            },
        },
    },
    schema::{product_attribute_values, products},
    shared::{
        database::DbPool,
        pagination::{PaginatedResult, Pagination},
    },
};

pub struct PostgresProductRepository {
    pool: DbPool,
}

impl PostgresProductRepository {
    pub fn new(pool: DbPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl ProductRepository for PostgresProductRepository {
    async fn insert(&self, product: Product) -> Result<(), ProductRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_pool_error)?;

        let product_id = product.id().value();

        let new_product = NewProductRow::from(&product);

        let new_attribute_values: Vec<NewProductAttributeValueRow> = product
            .attribute_values()
            .iter()
            .map(|value| NewProductAttributeValueRow::for_product(product_id, value))
            .collect();

        let result = conn
            .transaction::<_, TransactionError, _>(async |conn| {
                diesel::insert_into(products::table)
                    .values(&new_product)
                    .execute(conn)
                    .await?;

                if !new_attribute_values.is_empty() {
                    diesel::insert_into(product_attribute_values::table)
                        .values(&new_attribute_values)
                        .execute(conn)
                        .await?;
                }

                Ok(())
            })
            .await;

        result.map_err(map_transaction_error)
    }

    async fn find_by_id(&self, id: ProductId) -> Result<Option<Product>, ProductRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_pool_error)?;

        let result = conn
            .build_transaction()
            .repeatable_read()
            .read_only()
            .run::<_, TransactionError, _>(async |conn| {
                let row = products::table
                    .find(id.value())
                    .select(ProductRow::as_select())
                    .first::<ProductRow>(conn)
                    .await
                    .optional()?;

                let Some(row) = row else {
                    return Ok(None);
                };

                let product = load_product(conn, row).await?;

                Ok(Some(product))
            })
            .await;

        result.map_err(map_transaction_error)
    }

    async fn find_by_slug(
        &self,
        slug: &ProductSlug,
    ) -> Result<Option<Product>, ProductRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_pool_error)?;

        let result = conn
            .build_transaction()
            .repeatable_read()
            .read_only()
            .run::<_, TransactionError, _>(async |conn| {
                let row = products::table
                    .filter(products::slug.eq(slug.as_str()))
                    .select(ProductRow::as_select())
                    .first::<ProductRow>(conn)
                    .await
                    .optional()?;

                let Some(row) = row else {
                    return Ok(None);
                };

                let product = load_product(conn, row).await?;

                Ok(Some(product))
            })
            .await;

        result.map_err(map_transaction_error)
    }

    async fn update(&self, product: Product) -> Result<Product, ProductRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_pool_error)?;

        let product_id = product.id().value();
        let now = Utc::now();

        let result = conn
            .transaction::<_, TransactionError, _>(async |conn| {
                // Optimistic locking: the update only applies when the row
                // still carries the updated_at this aggregate was loaded
                // with. Without it, a stale copy could silently overwrite
                // a concurrent modification (including attribute values,
                // which are replaced wholesale below).
                let updated = diesel::update(
                    products::table
                        .find(product_id)
                        .filter(products::updated_at.eq(product.updated_at())),
                )
                .set((
                    products::title_fa.eq(product.title_fa().as_str()),
                    products::title_en.eq(product.title_en().as_str()),
                    products::slug.eq(product.slug().as_str()),
                    products::description.eq(product.description()),
                    products::updated_at.eq(now),
                ))
                .returning(ProductRow::as_returning())
                .get_result::<ProductRow>(conn)
                .await
                .optional()?;

                let Some(updated) = updated else {
                    let exists = products::table
                        .find(product_id)
                        .select(products::id)
                        .first::<Uuid>(conn)
                        .await
                        .optional()?
                        .is_some();

                    if exists {
                        return Err(ProductRepositoryError::Conflict.into());
                    }

                    return Err(ProductRepositoryError::NotFound.into());
                };

                diesel::delete(
                    product_attribute_values::table
                        .filter(product_attribute_values::product_id.eq(product_id)),
                )
                .execute(conn)
                .await?;

                let new_attribute_values: Vec<NewProductAttributeValueRow> = product
                    .attribute_values()
                    .iter()
                    .map(|value| NewProductAttributeValueRow::for_product(product_id, value))
                    .collect();

                if !new_attribute_values.is_empty() {
                    diesel::insert_into(product_attribute_values::table)
                        .values(&new_attribute_values)
                        .execute(conn)
                        .await?;
                }

                let updated_product = load_product(conn, updated).await?;

                Ok(updated_product)
            })
            .await;

        result.map_err(map_transaction_error)
    }

    async fn delete(&self, id: ProductId) -> Result<(), ProductRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_pool_error)?;

        // Product attribute values are removed by the ON DELETE CASCADE
        // foreign key, so a single statement is enough here.
        let affected = diesel::delete(products::table.find(id.value()))
            .execute(&mut conn)
            .await
            .map_err(map_diesel_error)?;

        if affected == 0 {
            return Err(ProductRepositoryError::NotFound);
        }

        Ok(())
    }

    async fn list(
        &self,
        pagination: Pagination,
    ) -> Result<PaginatedResult<Product>, ProductRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_pool_error)?;

        let result = conn
            .build_transaction()
            .repeatable_read()
            .read_only()
            .run::<_, TransactionError, _>(async |conn| {
                let total = products::table.count().get_result::<i64>(conn).await?;

                let rows = products::table
                    .order((products::created_at.desc(), products::id.desc()))
                    .limit(i64::from(pagination.per_page()))
                    .offset(pagination.offset() as i64)
                    .select(ProductRow::as_select())
                    .load::<ProductRow>(conn)
                    .await?;

                let product_ids: Vec<Uuid> = rows.iter().map(|row| row.id).collect();

                let attribute_value_rows = if product_ids.is_empty() {
                    Vec::new()
                } else {
                    product_attribute_values::table
                        .filter(product_attribute_values::product_id.eq_any(product_ids))
                        .order((
                            product_attribute_values::product_id.asc(),
                            product_attribute_values::attribute_id.asc(),
                        ))
                        .select(ProductAttributeValueRow::as_select())
                        .load::<ProductAttributeValueRow>(conn)
                        .await?
                };

                let items = map_product_rows(rows, attribute_value_rows)?;

                Ok(PaginatedResult {
                    items,
                    total: total as u64,
                    page: pagination.page(),
                    per_page: pagination.per_page(),
                })
            })
            .await;

        result.map_err(map_transaction_error)
    }
}

async fn load_product(
    conn: &mut AsyncPgConnection,
    row: ProductRow,
) -> Result<Product, ProductRepositoryError> {
    let attribute_value_rows = product_attribute_values::table
        .filter(product_attribute_values::product_id.eq(row.id))
        .order(product_attribute_values::attribute_id.asc())
        .select(ProductAttributeValueRow::as_select())
        .load::<ProductAttributeValueRow>(conn)
        .await
        .map_err(map_diesel_error)?;

    let attribute_values = map_product_attribute_value_rows(attribute_value_rows)?;

    map_product_row(row, attribute_values)
}

#[derive(Debug, thiserror::Error)]
enum TransactionError {
    #[error(transparent)]
    Diesel(#[from] diesel::result::Error),

    #[error(transparent)]
    Repository(#[from] ProductRepositoryError),
}

fn map_transaction_error(error: TransactionError) -> ProductRepositoryError {
    match error {
        TransactionError::Diesel(error) => map_diesel_error(error),
        TransactionError::Repository(error) => error,
    }
}

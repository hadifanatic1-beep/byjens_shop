use diesel::{dsl::max, prelude::*, result::Error as DieselError, sql_types::BigInt};
use diesel_async::{AsyncPgConnection, RunQueryDsl};
use uuid::Uuid;

use crate::{
    features::category::{
        application::ports::CategoryRepositoryError,
        domain::CategoryId,
        infrastructure::persistence::{
            mapping::map_diesel_error,
            models::{AdvisoryLockRow, CategoryHierarchyCheckRow},
        },
    },
    schema::categories,
};

const CATEGORY_TREE_LOCK_ID: i64 = 10_001;

pub(super) async fn acquire_hierarchy_lock(
    conn: &mut AsyncPgConnection,
) -> Result<(), DieselError> {
    diesel::sql_query(
        "SELECT 1 AS acquired FROM (SELECT pg_advisory_xact_lock($1)) AS lock_result",
    )
    .bind::<BigInt, _>(CATEGORY_TREE_LOCK_ID)
    .get_result::<AdvisoryLockRow>(conn)
    .await?;

    Ok(())
}

pub(super) async fn ensure_category_exists(
    conn: &mut AsyncPgConnection,
    category_id: Uuid,
) -> Result<(), CategoryRepositoryError> {
    categories::table
        .find(category_id)
        .select(categories::id)
        .first::<Uuid>(conn)
        .await
        .map_err(map_diesel_error)?;

    Ok(())
}

pub(super) async fn ensure_parent_exists(
    conn: &mut AsyncPgConnection,
    parent_id: Uuid,
) -> Result<(), CategoryRepositoryError> {
    categories::table
        .find(parent_id)
        .select(categories::id)
        .first::<Uuid>(conn)
        .await
        .map_err(|error| match error {
            DieselError::NotFound => CategoryRepositoryError::ParentNotFound,
            other => map_diesel_error(other),
        })?;

    Ok(())
}

pub(super) async fn ensure_category_has_no_children(
    conn: &mut AsyncPgConnection,
    category_id: Uuid,
) -> Result<(), CategoryRepositoryError> {
    let has_children = diesel::select(diesel::dsl::exists(
        categories::table.filter(categories::parent_id.eq(category_id)),
    ))
    .get_result::<bool>(conn)
    .await
    .map_err(map_diesel_error)?;

    if has_children {
        return Err(CategoryRepositoryError::HasChildren);
    }

    Ok(())
}

pub(super) async fn ensure_category_can_be_deleted(
    conn: &mut AsyncPgConnection,
    category_id: Uuid,
) -> Result<(), CategoryRepositoryError> {
    ensure_category_exists(conn, category_id).await?;
    ensure_category_has_no_children(conn, category_id).await?;

    Ok(())
}

pub(super) async fn max_sort_in_level(
    conn: &mut AsyncPgConnection,
    parent_id: Option<Uuid>,
) -> Result<Option<i32>, CategoryRepositoryError> {
    let max_sort = categories::table
        .filter(categories::parent_id.is_not_distinct_from(parent_id))
        .select(max(categories::sort))
        .first::<Option<i32>>(conn)
        .await
        .map_err(map_diesel_error)?;

    Ok(max_sort)
}

pub(super) async fn normalize_level_sort(
    conn: &mut AsyncPgConnection,
    parent_id: Option<Uuid>,
) -> Result<(), CategoryRepositoryError> {
    diesel::sql_query(
        r#"
        WITH ranked AS (
            SELECT
                id,
                ROW_NUMBER() OVER (ORDER BY sort ASC, created_at ASC, id ASC)::INT4 AS new_sort
            FROM categories
            WHERE ($1::UUID IS NULL AND parent_id IS NULL)
               OR parent_id = $1
        )
        UPDATE categories AS c
        SET sort = ranked.new_sort,
            updated_at = NOW()
        FROM ranked
        WHERE c.id = ranked.id
          AND c.sort IS DISTINCT FROM ranked.new_sort
        "#,
    )
    .bind::<diesel::sql_types::Nullable<diesel::sql_types::Uuid>, _>(parent_id)
    .execute(conn)
    .await
    .map_err(map_diesel_error)?;

    Ok(())
}

pub(super) async fn is_descendant_of(
    conn: &mut AsyncPgConnection,
    candidate_descendant_id: CategoryId,
    ancestor_id: CategoryId,
) -> Result<bool, CategoryRepositoryError> {
    let result = diesel::sql_query(
        r#"
        WITH RECURSIVE
        descendants(id) AS (
            SELECT id
            FROM categories
            WHERE id = $1

            UNION ALL

            SELECT child.id
            FROM categories AS child
            INNER JOIN descendants AS parent
                ON child.parent_id = parent.id
        )
        CYCLE id SET descendant_cycle_detected USING descendant_path,

        destination_ancestors(id, parent_id) AS (
            SELECT id, parent_id
            FROM categories
            WHERE id = $2

            UNION ALL

            SELECT parent.id, parent.parent_id
            FROM categories AS parent
            INNER JOIN destination_ancestors AS child
                ON parent.id = child.parent_id
        )
        CYCLE id SET ancestor_cycle_detected USING ancestor_path

        SELECT
            EXISTS (
                SELECT 1
                FROM descendants
                WHERE id = $2
            ) AS would_create_cycle,

            (
                EXISTS (
                    SELECT 1
                    FROM descendants
                    WHERE descendant_cycle_detected
                )
                OR
                EXISTS (
                    SELECT 1
                    FROM destination_ancestors
                    WHERE ancestor_cycle_detected
                )
            ) AS existing_cycle_detected
        "#,
    )
    .bind::<diesel::sql_types::Uuid, _>(ancestor_id.value())
    .bind::<diesel::sql_types::Uuid, _>(candidate_descendant_id.value())
    .get_result::<CategoryHierarchyCheckRow>(conn)
    .await
    .map_err(map_diesel_error)?;

    if result.existing_cycle_detected {
        return Err(CategoryRepositoryError::CorruptedHierarchy);
    }

    Ok(result.would_create_cycle)
}

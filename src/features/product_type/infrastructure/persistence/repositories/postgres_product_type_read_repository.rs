use std::collections::HashMap;

use async_trait::async_trait;
use diesel::{
    pg::Pg,
    prelude::*,
    sql_query,
    sql_types::{Array, BigInt, Uuid as SqlUuid},
};
use diesel_async::{AsyncPgConnection, RunQueryDsl};
use uuid::Uuid;

use crate::{
    features::product_type::{
        application::{
            dtos::ProductTypeListFilter,
            ports::{ProductTypeReadRepository, ProductTypeReadRepositoryError},
            read_models::{ProductTypeAttributeLink, ProductTypeListItem, ProductTypeSnapshot},
        },
        domain::ProductTypeId,
        infrastructure::persistence::{
            mapping::{
                database_error_mapper::map_read_storage_error,
                product_type_status::{product_type_status_from_db, product_type_status_to_db},
            },
            models::ProductTypeRow,
        },
    },
    schema::{product_type_attributes, product_types},
    shared::{database::DbPool, kernel::AttributeId, pagination::PaginatedResult},
};

pub struct PostgresProductTypeReadRepository {
    pool: DbPool,
}

impl PostgresProductTypeReadRepository {
    pub fn new(pool: DbPool) -> Self {
        Self { pool }
    }

    fn filtered_query<'a>(filter: &'a ProductTypeListFilter) -> product_types::BoxedQuery<'a, Pg> {
        let mut query = product_types::table.into_boxed::<Pg>();

        if let Some(search) = filter.search.as_deref() {
            let search = search.trim();

            if !search.is_empty() {
                let pattern = format!("%{search}%");

                query = query.filter(
                    product_types::code
                        .ilike(pattern.clone())
                        .or(product_types::title_fa.ilike(pattern.clone()))
                        .or(product_types::title_en.ilike(pattern)),
                );
            }
        }

        if let Some(status) = filter.status {
            query = query.filter(product_types::status.eq(product_type_status_to_db(status)));
        }

        query
    }

    async fn load_attribute_counts(
        conn: &mut AsyncPgConnection,
        product_type_ids: &[Uuid],
    ) -> Result<HashMap<Uuid, i64>, ProductTypeReadRepositoryError> {
        if product_type_ids.is_empty() {
            return Ok(HashMap::new());
        }

        let rows = sql_query(
            r"
            SELECT
                product_type_id,
                COUNT(attribute_id) AS total_count
            FROM product_type_attributes
            WHERE product_type_id = ANY($1)
            GROUP BY product_type_id
            ",
        )
        .bind::<Array<SqlUuid>, _>(product_type_ids.to_vec())
        .load::<ProductTypeAttributeCountsRow>(conn)
        .await
        .map_err(map_read_storage_error)?;

        Ok(rows
            .into_iter()
            .map(|row| (row.product_type_id, row.total_count))
            .collect())
    }

    fn map_row(
        row: ProductTypeRow,
        counts: &HashMap<Uuid, i64>,
    ) -> Result<ProductTypeListItem, ProductTypeReadRepositoryError> {
        let total = counts.get(&row.id).copied().unwrap_or_default();

        let attributes_count = usize::try_from(total).map_err(|_| {
            ProductTypeReadRepositoryError::InvalidStoredData(
                "Invalid product type attribute count".to_owned(),
            )
        })?;

        let status = product_type_status_from_db(&row.status).map_err(|error| {
            ProductTypeReadRepositoryError::InvalidStoredData(error.to_string())
        })?;

        Ok(ProductTypeListItem {
            id: ProductTypeId::from_uuid(row.id),
            code: row.code,
            title_fa: row.title_fa,
            title_en: row.title_en,
            status,
            attributes_count,
            created_at: row.created_at,
            updated_at: row.updated_at,
        })
    }

    async fn load_attribute_links(
        conn: &mut AsyncPgConnection,
        product_type_id: ProductTypeId,
    ) -> Result<Vec<ProductTypeAttributeLink>, ProductTypeReadRepositoryError> {
        let rows = product_type_attributes::table
            .filter(product_type_attributes::product_type_id.eq(product_type_id.value()))
            .order((
                product_type_attributes::created_at.asc(),
                product_type_attributes::attribute_id.asc(),
            ))
            .select((
                product_type_attributes::attribute_id,
                product_type_attributes::is_required,
                product_type_attributes::is_variant_axis,
            ))
            .load::<(Uuid, bool, bool)>(conn)
            .await
            .map_err(map_read_storage_error)?;

        Ok(rows
            .into_iter()
            .map(
                |(attribute_id, is_required, is_variant_axis)| ProductTypeAttributeLink {
                    attribute_id: AttributeId::from_uuid(attribute_id),
                    is_required,
                    is_variant_axis,
                },
            )
            .collect())
    }
}

#[async_trait]
impl ProductTypeReadRepository for PostgresProductTypeReadRepository {
    async fn list(
        &self,
        filter: ProductTypeListFilter,
    ) -> Result<PaginatedResult<ProductTypeListItem>, ProductTypeReadRepositoryError> {
        let mut connection = self.pool.get().await.map_err(map_read_storage_error)?;

        let pagination = filter.pagination;

        let result = connection
            .build_transaction()
            .repeatable_read()
            .read_only()
            .run::<_, ReadTransactionError, _>(async |conn| {
                let total: i64 = Self::filtered_query(&filter)
                    .count()
                    .get_result(conn)
                    .await?;

                let total = u64::try_from(total).map_err(|_| {
                    ProductTypeReadRepositoryError::InvalidStoredData(
                        "Invalid product type count".to_owned(),
                    )
                })?;

                let rows = Self::filtered_query(&filter)
                    .select(ProductTypeRow::as_select())
                    .order((product_types::created_at.desc(), product_types::id.asc()))
                    .limit(i64::from(pagination.per_page()))
                    .offset(pagination.offset() as i64)
                    .load::<ProductTypeRow>(conn)
                    .await?;

                let product_type_ids: Vec<Uuid> = rows.iter().map(|row| row.id).collect();
                let counts = Self::load_attribute_counts(conn, &product_type_ids).await?;

                let items = rows
                    .into_iter()
                    .map(|row| Self::map_row(row, &counts))
                    .collect::<Result<Vec<_>, _>>()?;

                Ok(PaginatedResult {
                    items,
                    total,
                    page: pagination.page(),
                    per_page: pagination.per_page(),
                })
            })
            .await;

        result.map_err(map_read_transaction_error)
    }

    async fn find_snapshot(
        &self,
        id: ProductTypeId,
    ) -> Result<Option<ProductTypeSnapshot>, ProductTypeReadRepositoryError> {
        let mut connection = self.pool.get().await.map_err(map_read_storage_error)?;

        let result = connection
            .build_transaction()
            .repeatable_read()
            .read_only()
            .run::<_, ReadTransactionError, _>(async |conn| {
                let row = product_types::table
                    .find(id.value())
                    .select(ProductTypeRow::as_select())
                    .first::<ProductTypeRow>(conn)
                    .await
                    .optional()?;

                let Some(row) = row else {
                    return Ok(None);
                };

                let status = product_type_status_from_db(&row.status).map_err(|error| {
                    ProductTypeReadRepositoryError::InvalidStoredData(error.to_string())
                })?;

                let attributes = Self::load_attribute_links(conn, id).await?;

                Ok(Some(ProductTypeSnapshot { status, attributes }))
            })
            .await;

        result.map_err(map_read_transaction_error)
    }
}

#[derive(Debug, QueryableByName)]
struct ProductTypeAttributeCountsRow {
    #[diesel(sql_type = SqlUuid)]
    product_type_id: Uuid,

    #[diesel(sql_type = BigInt)]
    total_count: i64,
}

#[derive(Debug, thiserror::Error)]
enum ReadTransactionError {
    #[error(transparent)]
    Diesel(#[from] diesel::result::Error),

    #[error(transparent)]
    Read(#[from] ProductTypeReadRepositoryError),
}

fn map_read_transaction_error(error: ReadTransactionError) -> ProductTypeReadRepositoryError {
    match error {
        ReadTransactionError::Diesel(error) => map_read_storage_error(error),
        ReadTransactionError::Read(error) => error,
    }
}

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
    features::attribute::{
        application::{
            dtos::AttributeListFilter,
            ports::{AttributeReadRepository, AttributeReadRepositoryError},
            read_models::{
                AttributeDetails, AttributeListItem, AttributeOptionDetails,
                AttributeValidationOption, AttributeValidationSnapshot,
            },
        },
        domain::value_objects::{AttributeId, AttributeOptionId, AttributeStatus},
        infrastructure::persistence::{
            mapping::{
                attribute_data_type::{attribute_data_type_from_db, attribute_data_type_to_db},
                attribute_status::{attribute_status_from_db, attribute_status_to_db},
                database_error_mapper::map_attribute_read_storage_error,
            },
            models::{AttributeOptionRow, AttributeRow},
        },
    },
    schema::{attribute_options, attributes},
    shared::{database::DbPool, pagination::PaginatedResult},
};

pub struct PostgresAttributeReadRepository {
    pool: DbPool,
}

impl PostgresAttributeReadRepository {
    pub fn new(pool: DbPool) -> Self {
        Self { pool }
    }

    fn filtered_query<'a>(filter: &'a AttributeListFilter) -> attributes::BoxedQuery<'a, Pg> {
        let mut query = attributes::table.into_boxed::<Pg>();

        if let Some(search) = filter.search.as_deref() {
            let search = search.trim();

            if !search.is_empty() {
                let pattern = format!("%{search}%");

                query = query.filter(
                    attributes::code
                        .ilike(pattern.clone())
                        .or(attributes::title_fa.ilike(pattern.clone()))
                        .or(attributes::title_en.ilike(pattern)),
                );
            }
        }

        if let Some(status) = filter.status {
            query = query.filter(attributes::status.eq(attribute_status_to_db(status)));
        }

        if let Some(data_type) = filter.data_type {
            query = query.filter(attributes::data_type.eq(attribute_data_type_to_db(data_type)));
        }

        query
    }

    async fn load_option_counts(
        conn: &mut AsyncPgConnection,
        attribute_ids: &[Uuid],
    ) -> Result<HashMap<Uuid, OptionCounts>, AttributeReadRepositoryError> {
        if attribute_ids.is_empty() {
            return Ok(HashMap::new());
        }

        let rows = sql_query(
            r#"
            SELECT
                attribute_id,
                COUNT(id) AS total_count,
                COUNT(id) FILTER (WHERE is_active = TRUE) AS active_count
            FROM attribute_options
            WHERE attribute_id = ANY($1)
            GROUP BY attribute_id
            "#,
        )
        .bind::<Array<SqlUuid>, _>(attribute_ids.to_vec())
        .load::<AttributeOptionCountsRow>(conn)
        .await
        .map_err(map_attribute_read_storage_error)?;

        Ok(rows
            .into_iter()
            .map(|row| {
                (
                    row.attribute_id,
                    OptionCounts {
                        total: row.total_count,
                        active: row.active_count,
                    },
                )
            })
            .collect())
    }

    fn map_row(
        row: AttributeRow,
        counts: &HashMap<Uuid, OptionCounts>,
    ) -> Result<AttributeListItem, AttributeReadRepositoryError> {
        let option_counts = counts.get(&row.id).copied().unwrap_or_default();

        let options_count = usize::try_from(option_counts.total).map_err(|_| {
            AttributeReadRepositoryError::InvalidStoredData("Invalid options count".to_owned())
        })?;

        let active_options_count = usize::try_from(option_counts.active).map_err(|_| {
            AttributeReadRepositoryError::InvalidStoredData(
                "Invalid active options count".to_owned(),
            )
        })?;

        let data_type = attribute_data_type_from_db(&row.data_type)
            .map_err(|error| AttributeReadRepositoryError::InvalidStoredData(error.to_string()))?;

        let status = attribute_status_from_db(&row.status)
            .map_err(|error| AttributeReadRepositoryError::InvalidStoredData(error.to_string()))?;

        Ok(AttributeListItem {
            id: AttributeId::from_uuid(row.id),
            code: row.code,
            title_fa: row.title_fa,
            title_en: row.title_en,
            data_type,
            status,
            options_count,
            active_options_count,
            created_at: row.created_at,
            updated_at: row.updated_at,
        })
    }
}

#[async_trait]
impl AttributeReadRepository for PostgresAttributeReadRepository {
    async fn list(
        &self,
        filter: AttributeListFilter,
    ) -> Result<PaginatedResult<AttributeListItem>, AttributeReadRepositoryError> {
        let mut connection = self
            .pool
            .get()
            .await
            .map_err(map_attribute_read_storage_error)?;

        let pagination = filter.pagination;

        let result = connection
            .build_transaction()
            .repeatable_read()
            .read_only()
            .run::<_, ReadTransactionError, _>(async |conn| {
                // 1. Count matching attributes.
                let total: i64 = Self::filtered_query(&filter)
                    .count()
                    .get_result(conn)
                    .await?;

                let total = u64::try_from(total).map_err(|_| {
                    AttributeReadRepositoryError::InvalidStoredData(
                        "Invalid attribute count".to_owned(),
                    )
                })?;

                // 2. Load the requested page.
                let rows = Self::filtered_query(&filter)
                    .select(AttributeRow::as_select())
                    .order((attributes::created_at.desc(), attributes::id.asc()))
                    .limit(i64::from(pagination.per_page()))
                    .offset(pagination.offset() as i64)
                    .load::<AttributeRow>(conn)
                    .await?;

                // 3. Collect IDs of attributes in this page.
                let attribute_ids = rows.iter().map(|row| row.id).collect::<Vec<_>>();

                // 4. Load total and active option counts.
                let option_counts = Self::load_option_counts(conn, &attribute_ids).await?;

                // 5. Map database rows to read models.
                let items = rows
                    .into_iter()
                    .map(|row| Self::map_row(row, &option_counts))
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

    // Assignment eligibility is checked when a product value is written.
    // Deactivation/archive does not retroactively invalidate stored values.
    async fn find_validation_snapshots(
        &self,
        attribute_ids: &[AttributeId],
    ) -> Result<HashMap<AttributeId, AttributeValidationSnapshot>, AttributeReadRepositoryError>
    {
        let mut connection = self
            .pool
            .get()
            .await
            .map_err(map_attribute_read_storage_error)?;

        let result = connection
            .build_transaction()
            .repeatable_read()
            .read_only()
            .run::<_, ReadTransactionError, _>(async |conn| {
                if attribute_ids.is_empty() {
                    return Ok(HashMap::new());
                }

                let ids: Vec<Uuid> = attribute_ids.iter().map(|id| id.value()).collect();
                let attribute_rows = attributes::table
                    .filter(attributes::id.eq_any(&ids))
                    .select(AttributeRow::as_select())
                    .load::<AttributeRow>(conn)
                    .await?;
                let option_rows = attribute_options::table
                    .filter(attribute_options::attribute_id.eq_any(&ids))
                    .order((
                        attribute_options::attribute_id.asc(),
                        attribute_options::sort_order.asc(),
                    ))
                    .select(AttributeOptionRow::as_select())
                    .load::<AttributeOptionRow>(conn)
                    .await?;

                let mut options_by_attribute: HashMap<AttributeId, Vec<AttributeValidationOption>> =
                    HashMap::new();
                for row in option_rows {
                    options_by_attribute
                        .entry(AttributeId::from_uuid(row.attribute_id))
                        .or_default()
                        .push(AttributeValidationOption {
                            id: AttributeOptionId::from_uuid(row.id),
                            is_active: row.is_active,
                        });
                }

                let mut snapshots = HashMap::with_capacity(attribute_rows.len());
                for row in attribute_rows {
                    let id = AttributeId::from_uuid(row.id);
                    let data_type =
                        attribute_data_type_from_db(&row.data_type).map_err(|error| {
                            AttributeReadRepositoryError::InvalidStoredData(error.to_string())
                        })?;
                    let status = attribute_status_from_db(&row.status).map_err(|error| {
                        AttributeReadRepositoryError::InvalidStoredData(error.to_string())
                    })?;
                    snapshots.insert(
                        id,
                        AttributeValidationSnapshot {
                            attribute_id: id,
                            status,
                            data_type,
                            options: options_by_attribute.remove(&id).unwrap_or_default(),
                        },
                    );
                }
                Ok(snapshots)
            })
            .await;

        result.map_err(map_read_transaction_error)
    }

    async fn find_details_by_ids(
        &self,
        attribute_ids: &[AttributeId],
    ) -> Result<HashMap<AttributeId, AttributeDetails>, AttributeReadRepositoryError> {
        let mut connection = self
            .pool
            .get()
            .await
            .map_err(map_attribute_read_storage_error)?;

        let result = connection
            .build_transaction()
            .repeatable_read()
            .read_only()
            .run::<_, ReadTransactionError, _>(async |conn| {
                if attribute_ids.is_empty() {
                    return Ok(HashMap::new());
                }

                let ids: Vec<Uuid> = attribute_ids.iter().map(|id| id.value()).collect();
                let attribute_rows = attributes::table
                    .filter(attributes::id.eq_any(&ids))
                    .select(AttributeRow::as_select())
                    .load::<AttributeRow>(conn)
                    .await?;
                let option_rows = attribute_options::table
                    .filter(attribute_options::attribute_id.eq_any(&ids))
                    .order((
                        attribute_options::attribute_id.asc(),
                        attribute_options::sort_order.asc(),
                    ))
                    .select(AttributeOptionRow::as_select())
                    .load::<AttributeOptionRow>(conn)
                    .await?;

                let mut options_by_attribute: HashMap<AttributeId, Vec<AttributeOptionDetails>> =
                    HashMap::new();
                for row in option_rows {
                    options_by_attribute
                        .entry(AttributeId::from_uuid(row.attribute_id))
                        .or_default()
                        .push(AttributeOptionDetails {
                            id: AttributeOptionId::from_uuid(row.id),
                            code: row.code,
                            title_fa: row.title_fa,
                            title_en: row.title_en,
                        });
                }

                let mut details = HashMap::with_capacity(attribute_rows.len());
                for row in attribute_rows {
                    let id = AttributeId::from_uuid(row.id);
                    let data_type =
                        attribute_data_type_from_db(&row.data_type).map_err(|error| {
                            AttributeReadRepositoryError::InvalidStoredData(error.to_string())
                        })?;
                    details.insert(
                        id,
                        AttributeDetails {
                            attribute_id: id,
                            code: row.code,
                            title_fa: row.title_fa,
                            title_en: row.title_en,
                            data_type,
                            unit: row.unit,
                            options: options_by_attribute.remove(&id).unwrap_or_default(),
                        },
                    );
                }
                Ok(details)
            })
            .await;

        result.map_err(map_read_transaction_error)
    }

    async fn find_active_details_by_ids(
        &self,
        attribute_ids: &[AttributeId],
    ) -> Result<HashMap<AttributeId, AttributeDetails>, AttributeReadRepositoryError> {
        let mut connection = self
            .pool
            .get()
            .await
            .map_err(map_attribute_read_storage_error)?;

        let result = connection
            .build_transaction()
            .repeatable_read()
            .read_only()
            .run::<_, ReadTransactionError, _>(async |conn| {
                if attribute_ids.is_empty() {
                    return Ok(HashMap::new());
                }

                let ids: Vec<Uuid> = attribute_ids.iter().map(|id| id.value()).collect();
                let attribute_rows = attributes::table
                    .filter(attributes::id.eq_any(&ids))
                    .filter(
                        attributes::status
                            .eq(attribute_status_to_db(AttributeStatus::Active)),
                    )
                    .select(AttributeRow::as_select())
                    .load::<AttributeRow>(conn)
                    .await?;
                let option_rows = attribute_options::table
                    .filter(attribute_options::attribute_id.eq_any(&ids))
                    .filter(attribute_options::is_active.eq(true))
                    .order((
                        attribute_options::attribute_id.asc(),
                        attribute_options::sort_order.asc(),
                    ))
                    .select(AttributeOptionRow::as_select())
                    .load::<AttributeOptionRow>(conn)
                    .await?;

                let mut options_by_attribute: HashMap<AttributeId, Vec<AttributeOptionDetails>> =
                    HashMap::new();
                for row in option_rows {
                    options_by_attribute
                        .entry(AttributeId::from_uuid(row.attribute_id))
                        .or_default()
                        .push(AttributeOptionDetails {
                            id: AttributeOptionId::from_uuid(row.id),
                            code: row.code,
                            title_fa: row.title_fa,
                            title_en: row.title_en,
                        });
                }

                let mut details = HashMap::with_capacity(attribute_rows.len());
                for row in attribute_rows {
                    let id = AttributeId::from_uuid(row.id);
                    let data_type =
                        attribute_data_type_from_db(&row.data_type).map_err(|error| {
                            AttributeReadRepositoryError::InvalidStoredData(error.to_string())
                        })?;
                    details.insert(
                        id,
                        AttributeDetails {
                            attribute_id: id,
                            code: row.code,
                            title_fa: row.title_fa,
                            title_en: row.title_en,
                            data_type,
                            unit: row.unit,
                            options: options_by_attribute.remove(&id).unwrap_or_default(),
                        },
                    );
                }
                Ok(details)
            })
            .await;

        result.map_err(map_read_transaction_error)
    }
}

// --------------------------------------------------
// Private read model for aggregated option counts
// --------------------------------------------------

#[derive(Debug, Clone, Copy, Default)]
struct OptionCounts {
    total: i64,
    active: i64,
}

// --------------------------------------------------
// Raw SQL result mapping
// --------------------------------------------------

#[derive(Debug, QueryableByName)]
struct AttributeOptionCountsRow {
    #[diesel(sql_type = SqlUuid)]
    attribute_id: Uuid,

    #[diesel(sql_type = BigInt)]
    total_count: i64,

    #[diesel(sql_type = BigInt)]
    active_count: i64,
}

// --------------------------------------------------
// Transaction error mapping
// --------------------------------------------------

#[derive(Debug, thiserror::Error)]
enum ReadTransactionError {
    #[error(transparent)]
    Diesel(#[from] diesel::result::Error),

    #[error(transparent)]
    Repository(#[from] AttributeReadRepositoryError),
}

fn map_read_transaction_error(error: ReadTransactionError) -> AttributeReadRepositoryError {
    match error {
        ReadTransactionError::Diesel(error) => map_attribute_read_storage_error(error),
        ReadTransactionError::Repository(error) => error,
    }
}

use std::collections::HashMap;

use async_trait::async_trait;
use chrono::{DateTime, Duration, Utc};
use diesel::prelude::*;
use diesel_async::{AsyncConnection, RunQueryDsl};
use uuid::Uuid;

use crate::{
    features::product_type::{
        application::ports::{AxisConfigRepository, AxisConfigRepositoryError},
        domain::{
            AxisConfig, AxisConfigError, AxisConfigStatus, AxisConfigVersionId,
            AxisConfigVersionNo, ProductTypeError, ProductTypeStatus,
        },
        infrastructure::persistence::{
            mapping::{
                axis_config_row_mapper::{
                    axis_config_status_from_db, axis_config_status_to_db, map_axis_config_row,
                },
                database_error_mapper::{map_axis_diesel_error, map_axis_pool_error},
                map_product_type_row, product_type_status_from_db,
            },
            models::{AxisConfigVersionRow, NewAxisConfigVersionRow, ProductTypeRow},
        },
    },
    schema::{
        attribute_options, attributes, product_type_attributes,
        product_type_axis_config_version_axes, product_type_axis_config_versions, product_types,
    },
    shared::{database::DbPool, kernel::{AttributeId, ProductTypeId}},
};

#[derive(Clone)]
pub struct PostgresAxisConfigRepository {
    pool: DbPool,
}

impl PostgresAxisConfigRepository {
    pub fn new(pool: DbPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl AxisConfigRepository for PostgresAxisConfigRepository {
    async fn create_draft(
        &self,
        product_type_id: ProductTypeId,
        now: DateTime<Utc>,
    ) -> Result<AxisConfig, AxisConfigRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_axis_pool_error)?;

        let result = conn
            .transaction::<_, TransactionError, _>(async |conn| {
                let existing = lock_product_type_row(conn, product_type_id).await?;

                if parse_product_type_status(&existing.status)? == ProductTypeStatus::Archived {
                    return Err(AxisConfigRepositoryError::ProductTypeArchived.into());
                }

                // At most one editable draft per product type. The
                // check runs under the product type row lock; the
                // partial unique index is the backstop.
                let draft_exists = diesel::select(diesel::dsl::exists(
                    product_type_axis_config_versions::table
                        .filter(
                            product_type_axis_config_versions::product_type_id
                                .eq(product_type_id.value()),
                        )
                        .filter(
                            product_type_axis_config_versions::status
                                .eq(axis_config_status_to_db(AxisConfigStatus::Draft)),
                        ),
                ))
                .get_result::<bool>(conn)
                .await?;

                if draft_exists {
                    return Err(AxisConfigRepositoryError::DraftAlreadyExists.into());
                }

                let highest_version_no =
                    next_version_no(conn, product_type_id).await?;

                let version_id = AxisConfigVersionId::new();
                let row = NewAxisConfigVersionRow {
                    id: version_id.value(),
                    product_type_id: product_type_id.value(),
                    version_no: highest_version_no.value(),
                    status: axis_config_status_to_db(AxisConfigStatus::Draft).to_owned(),
                    created_at: now,
                    sealed_at: None,
                };

                diesel::insert_into(product_type_axis_config_versions::table)
                    .values(&row)
                    .execute(conn)
                    .await?;

                Ok(AxisConfig::create_draft(
                    version_id,
                    product_type_id,
                    highest_version_no,
                    now,
                ))
            })
            .await;

        result.map_err(map_transaction_error)
    }

    async fn add_axis(
        &self,
        product_type_id: ProductTypeId,
        version_id: AxisConfigVersionId,
        attribute_id: AttributeId,
    ) -> Result<(), AxisConfigRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_axis_pool_error)?;

        let result = conn
            .transaction::<_, TransactionError, _>(async |conn| {
                let product_type = lock_product_type_row(conn, product_type_id).await?;

                if parse_product_type_status(&product_type.status)?
                    == ProductTypeStatus::Archived
                {
                    return Err(AxisConfigRepositoryError::ProductTypeArchived.into());
                }

                let version_row =
                    lock_version_row(conn, product_type_id, version_id).await?;

                // The link must exist for this product type. The
                // composite FK on the axes table enforces the same
                // rule atomically; this explicit check produces
                // the precise error under the product type lock,
                // so the link set cannot change between check and
                // insert (detach takes the same lock first).
                let linked = diesel::select(diesel::dsl::exists(
                    product_type_attributes::table
                        .filter(
                            product_type_attributes::product_type_id
                                .eq(product_type_id.value()),
                        )
                        .filter(
                            product_type_attributes::attribute_id.eq(attribute_id.value()),
                        ),
                ))
                .get_result::<bool>(conn)
                .await?;

                if !linked {
                    return Err(AxisConfigRepositoryError::AttributeNotLinked.into());
                }

                let axes = load_axis_ids(conn, version_id).await?;
                let mut config = map_axis_config_row(version_row, axes)?;
                config
                    .add_axis(attribute_id)
                    .map_err(map_axis_domain_error)?;

                let sort_order = next_sort_order(conn, version_id).await?;

                diesel::insert_into(product_type_axis_config_version_axes::table)
                    .values((
                        product_type_axis_config_version_axes::product_type_id
                            .eq(product_type_id.value()),
                        product_type_axis_config_version_axes::axis_config_version_id
                            .eq(version_id.value()),
                        product_type_axis_config_version_axes::attribute_id
                            .eq(attribute_id.value()),
                        product_type_axis_config_version_axes::sort_order.eq(sort_order),
                    ))
                    .execute(conn)
                    .await?;

                Ok(())
            })
            .await;

        result.map_err(map_transaction_error)
    }

    async fn remove_axis(
        &self,
        product_type_id: ProductTypeId,
        version_id: AxisConfigVersionId,
        attribute_id: AttributeId,
    ) -> Result<(), AxisConfigRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_axis_pool_error)?;

        let result = conn
            .transaction::<_, TransactionError, _>(async |conn| {
                let product_type = lock_product_type_row(conn, product_type_id).await?;

                if parse_product_type_status(&product_type.status)?
                    == ProductTypeStatus::Archived
                {
                    return Err(AxisConfigRepositoryError::ProductTypeArchived.into());
                }

                let version_row =
                    lock_version_row(conn, product_type_id, version_id).await?;

                let axes = load_axis_ids(conn, version_id).await?;
                let mut config = map_axis_config_row(version_row, axes)?;
                config
                    .remove_axis(attribute_id)
                    .map_err(map_axis_domain_error)?;

                diesel::delete(
                    product_type_axis_config_version_axes::table.filter(
                        product_type_axis_config_version_axes::axis_config_version_id
                            .eq(version_id.value()),
                    )
                    .filter(
                        product_type_axis_config_version_axes::attribute_id
                            .eq(attribute_id.value()),
                    ),
                )
                .execute(conn)
                .await?;

                Ok(())
            })
            .await;

        result.map_err(map_transaction_error)
    }

    async fn seal_and_publish(
        &self,
        product_type_id: ProductTypeId,
        version_id: AxisConfigVersionId,
        now: DateTime<Utc>,
    ) -> Result<AxisConfig, AxisConfigRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_axis_pool_error)?;

        let result = conn
            .transaction::<_, TransactionError, _>(async |conn| {
                // Lock order: product type row, then the version
                // row, then attribute rows in id order. Holding
                // the type lock serializes against attach/detach,
                // draft edits and other seals; holding the
                // attribute locks serializes against attribute
                // lifecycle and option changes — so every fact
                // revalidated below is stable until commit.
                let product_type_row = lock_product_type_row(conn, product_type_id).await?;

                if parse_product_type_status(&product_type_row.status)?
                    == ProductTypeStatus::Archived
                {
                    return Err(AxisConfigRepositoryError::ProductTypeArchived.into());
                }

                let version_row =
                    lock_version_row(conn, product_type_id, version_id).await?;

                if axis_config_status_from_db(&version_row.status)?
                    != AxisConfigStatus::Draft
                {
                    return Err(AxisConfigRepositoryError::VersionAlreadySealed.into());
                }

                let axes = load_axis_ids(conn, version_id).await?;

                validate_sealable_attributes(conn, &axes).await?;

                // PostgreSQL rounds timestamptz to microseconds;
                // keep the persisted timestamps monotonic against
                // the values already stored.
                let seal_time = std::cmp::max(now, version_row.created_at);
                let publish_time = std::cmp::max(
                    seal_time,
                    product_type_row.updated_at + Duration::microseconds(1),
                );

                let mut config = map_axis_config_row(version_row, axes.clone())?;
                config.seal(seal_time).map_err(map_axis_domain_error)?;

                // Domain-level publish on the reconstituted type:
                // refuses archived types and non-monotonic
                // timestamps even though the row was already
                // checked above.
                let mut product_type = map_product_type_row(product_type_row).map_err(
                    |error| AxisConfigRepositoryError::InvalidStoredData(error.to_string()),
                )?;
                product_type
                    .publish_axis_config_version(version_id, publish_time)
                    .map_err(map_product_type_domain_error)?;

                diesel::update(
                    product_type_axis_config_versions::table.find(version_id.value()),
                )
                .set((
                    product_type_axis_config_versions::status
                        .eq(axis_config_status_to_db(AxisConfigStatus::Sealed)),
                    product_type_axis_config_versions::sealed_at.eq(seal_time),
                ))
                .execute(conn)
                .await?;

                // The current pointer moves in the same
                // transaction: seal and publish are atomic, and
                // the composite FK guarantees the pointer only
                // ever references a sealed version of this type.
                diesel::update(product_types::table.find(product_type_id.value()))
                    .set((
                        product_types::current_axis_config_version_id.eq(version_id.value()),
                        product_types::updated_at.eq(publish_time),
                    ))
                    .execute(conn)
                    .await?;

                Ok(config)
            })
            .await;

        result.map_err(map_transaction_error)
    }
}

/// Locks the product type row (`FOR UPDATE`) and returns the full
/// stored row. Missing row -> `NotFound`.
async fn lock_product_type_row(
    conn: &mut diesel_async::AsyncPgConnection,
    product_type_id: ProductTypeId,
) -> Result<ProductTypeRow, TransactionError> {
    product_types::table
        .find(product_type_id.value())
        .for_update()
        .select(ProductTypeRow::as_select())
        .first::<ProductTypeRow>(conn)
        .await
        .optional()?
        .ok_or_else(|| AxisConfigRepositoryError::NotFound.into())
}

/// Locks the version row and verifies it belongs to the given
/// product type. A missing version and another type's version are
/// indistinguishable: both are `VersionNotFound`.
async fn lock_version_row(
    conn: &mut diesel_async::AsyncPgConnection,
    product_type_id: ProductTypeId,
    version_id: AxisConfigVersionId,
) -> Result<AxisConfigVersionRow, TransactionError> {
    let row = product_type_axis_config_versions::table
        .find(version_id.value())
        .for_update()
        .select(AxisConfigVersionRow::as_select())
        .first::<AxisConfigVersionRow>(conn)
        .await
        .optional()?
        .ok_or(AxisConfigRepositoryError::VersionNotFound)?;

    if row.product_type_id != product_type_id.value() {
        return Err(AxisConfigRepositoryError::VersionNotFound.into());
    }

    Ok(row)
}

/// Loads the version's axis attribute ids in configuration order.
async fn load_axis_ids(
    conn: &mut diesel_async::AsyncPgConnection,
    version_id: AxisConfigVersionId,
) -> Result<Vec<AttributeId>, TransactionError> {
    let rows = product_type_axis_config_version_axes::table
        .filter(
            product_type_axis_config_version_axes::axis_config_version_id
                .eq(version_id.value()),
        )
        .order(product_type_axis_config_version_axes::sort_order.asc())
        .select(product_type_axis_config_version_axes::attribute_id)
        .load::<Uuid>(conn)
        .await?;

    Ok(rows.into_iter().map(AttributeId::from_uuid).collect())
}

/// The next version number for a product type. Runs under the
/// product type row lock, so concurrent draft creation for the
/// same type serializes and numbers stay gap-free per type.
async fn next_version_no(
    conn: &mut diesel_async::AsyncPgConnection,
    product_type_id: ProductTypeId,
) -> Result<AxisConfigVersionNo, TransactionError> {
    let highest = product_type_axis_config_versions::table
        .filter(
            product_type_axis_config_versions::product_type_id
                .eq(product_type_id.value()),
        )
        .select(diesel::dsl::max(product_type_axis_config_versions::version_no))
        .first::<Option<i32>>(conn)
        .await?;

    let next = highest.unwrap_or(0).checked_add(1).ok_or_else(|| {
        AxisConfigRepositoryError::InvalidStoredData(
            "axis configuration version number overflow".to_owned(),
        )
    })?;

    AxisConfigVersionNo::new(next)
        .map_err(|error| AxisConfigRepositoryError::InvalidStoredData(error.to_string()))
        .map_err(TransactionError::from)
}

/// The next free sort order within a draft version. Runs under
/// the version row lock, so concurrent adds cannot collide.
async fn next_sort_order(
    conn: &mut diesel_async::AsyncPgConnection,
    version_id: AxisConfigVersionId,
) -> Result<i32, TransactionError> {
    let highest = product_type_axis_config_version_axes::table
        .filter(
            product_type_axis_config_version_axes::axis_config_version_id
                .eq(version_id.value()),
        )
        .select(diesel::dsl::max(
            product_type_axis_config_version_axes::sort_order,
        ))
        .first::<Option<i32>>(conn)
        .await?;

    Ok(highest.unwrap_or(0) + 1)
}

/// Revalidates every axis attribute at sealing time against the
/// locked rows: the attribute must exist, be active, be select,
/// and have at least one active option (the attribute feature's
/// activation invariant). The caller holds the product type and
/// version locks; this takes the attribute locks in id order.
async fn validate_sealable_attributes(
    conn: &mut diesel_async::AsyncPgConnection,
    axis_ids: &[AttributeId],
) -> Result<(), TransactionError> {
    if axis_ids.is_empty() {
        return Ok(());
    }

    let mut sorted_ids: Vec<Uuid> = axis_ids.iter().map(|id| id.value()).collect();
    sorted_ids.sort_unstable();
    sorted_ids.dedup();

    let locked_attributes = attributes::table
        .select((attributes::id, attributes::status, attributes::data_type))
        .filter(attributes::id.eq_any(&sorted_ids))
        .order(attributes::id.asc())
        .for_update()
        .load::<(Uuid, String, String)>(conn)
        .await?;

    let attribute_by_id: HashMap<Uuid, (&str, &str)> = locked_attributes
        .iter()
        .map(|(id, status, data_type)| (*id, (status.as_str(), data_type.as_str())))
        .collect();

    for attribute_id in axis_ids {
        let Some((status, data_type)) = attribute_by_id.get(&attribute_id.value()) else {
            return Err(AxisConfigRepositoryError::AxisAttributeNotFound.into());
        };

        match *status {
            "draft" | "active" | "archived" => {}
            other => {
                return Err(AxisConfigRepositoryError::InvalidStoredData(format!(
                    "unknown attribute status '{other}'"
                ))
                .into());
            }
        }

        if *status != "active" {
            return Err(AxisConfigRepositoryError::AxisAttributeNotActive.into());
        }

        if *data_type != "select" {
            return Err(AxisConfigRepositoryError::AxisAttributeNotSelect.into());
        }

        let has_active_option = diesel::select(diesel::dsl::exists(
            attribute_options::table
                .filter(attribute_options::attribute_id.eq(attribute_id.value()))
                .filter(attribute_options::is_active.eq(true)),
        ))
        .get_result::<bool>(conn)
        .await?;

        if !has_active_option {
            return Err(AxisConfigRepositoryError::AxisAttributeNoActiveOptions.into());
        }
    }

    Ok(())
}

fn parse_product_type_status(
    stored: &str,
) -> Result<ProductTypeStatus, AxisConfigRepositoryError> {
    product_type_status_from_db(stored).map_err(|error| {
        AxisConfigRepositoryError::InvalidStoredData(error.to_string())
    })
}

fn map_axis_domain_error(error: AxisConfigError) -> AxisConfigRepositoryError {
    match error {
        AxisConfigError::DuplicateAxis => AxisConfigRepositoryError::DuplicateAxis,
        AxisConfigError::AxisNotFound => AxisConfigRepositoryError::AxisNotFound,
        AxisConfigError::AlreadySealed => AxisConfigRepositoryError::VersionAlreadySealed,
        other => AxisConfigRepositoryError::InvalidStoredData(other.to_string()),
    }
}

fn map_product_type_domain_error(error: ProductTypeError) -> AxisConfigRepositoryError {
    match error {
        ProductTypeError::Archived => AxisConfigRepositoryError::ProductTypeArchived,
        other => AxisConfigRepositoryError::InvalidStoredData(other.to_string()),
    }
}

#[derive(Debug, thiserror::Error)]
enum TransactionError {
    #[error(transparent)]
    Diesel(#[from] diesel::result::Error),

    #[error(transparent)]
    Repository(#[from] AxisConfigRepositoryError),
}

fn map_transaction_error(error: TransactionError) -> AxisConfigRepositoryError {
    match error {
        TransactionError::Diesel(error) => map_axis_diesel_error(error),
        TransactionError::Repository(error) => error,
    }
}

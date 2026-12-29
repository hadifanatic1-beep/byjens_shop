use async_trait::async_trait;
use chrono::{DateTime, Duration, Utc};
use diesel::prelude::*;
use diesel_async::{AsyncConnection, RunQueryDsl};
use uuid::Uuid;

use crate::{
    features::product_type::{
        application::{
            ports::{ProductTypeRepository, ProductTypeRepositoryError},
            read_models::ProductTypeAttributeLink,
        },
        domain::{
            ProductType, ProductTypeCode, ProductTypeError, ProductTypeId, ProductTypeStatus,
        },
        infrastructure::persistence::{
            mapping::{
                database_error_mapper::{map_diesel_error, map_pool_error},
                map_product_type_row, product_type_status_from_db, product_type_status_to_db,
            },
            models::{NewProductTypeRow, ProductTypeRow},
        },
    },
    schema::{attributes, product_type_attributes, product_types, product_variants, products},
    shared::{database::DbPool, kernel::AttributeId},
};

#[derive(Clone)]
pub struct PostgresProductTypeRepository {
    pool: DbPool,
}

impl PostgresProductTypeRepository {
    pub fn new(pool: DbPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl ProductTypeRepository for PostgresProductTypeRepository {
    async fn insert(&self, product_type: ProductType) -> Result<(), ProductTypeRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_pool_error)?;

        let result = conn
            .transaction::<_, TransactionError, _>(async |conn| {
                let row = NewProductTypeRow {
                    id: product_type.id().value(),
                    code: product_type.code().as_str().to_owned(),
                    title_fa: product_type.title_fa().as_str().to_owned(),
                    title_en: product_type.title_en().as_str().to_owned(),
                    description: product_type.description().map(str::to_owned),
                    status: product_type_status_to_db(product_type.status()).to_owned(),
                    created_at: product_type.created_at(),
                    updated_at: product_type.updated_at(),
                };

                diesel::insert_into(product_types::table)
                    .values(&row)
                    .execute(conn)
                    .await?;

                Ok(())
            })
            .await;

        result.map_err(map_transaction_error)
    }

    async fn update(
        &self,
        product_type: ProductType,
        expected_updated_at: DateTime<Utc>,
    ) -> Result<ProductType, ProductTypeRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_pool_error)?;

        let result = conn
            .transaction::<_, TransactionError, _>(async |conn| {
                let product_type_id = product_type.id().value();

                let existing = product_types::table
                    .find(product_type_id)
                    .for_update()
                    .select(ProductTypeRow::as_select())
                    .first::<ProductTypeRow>(conn)
                    .await
                    .optional()?;

                let Some(existing) = existing else {
                    return Err(ProductTypeRepositoryError::NotFound.into());
                };

                if existing.updated_at != expected_updated_at {
                    return Err(ProductTypeRepositoryError::Conflict.into());
                }

                // PostgreSQL timestamps have microsecond precision. Advance the
                // persisted token by at least one microsecond so two successful
                // writes can never share the same optimistic-lock version.
                let updated_at = std::cmp::max(
                    product_type.updated_at(),
                    existing.updated_at + Duration::microseconds(1),
                );

                diesel::update(product_types::table.find(product_type_id))
                    .set((
                        product_types::title_fa.eq(product_type.title_fa().as_str().to_owned()),
                        product_types::title_en.eq(product_type.title_en().as_str().to_owned()),
                        product_types::description
                            .eq(product_type.description().map(str::to_owned)),
                        product_types::status
                            .eq(product_type_status_to_db(product_type.status()).to_owned()),
                        product_types::updated_at.eq(updated_at),
                    ))
                    .execute(conn)
                    .await?;

                let row = product_types::table
                    .find(product_type_id)
                    .select(ProductTypeRow::as_select())
                    .first::<ProductTypeRow>(conn)
                    .await?;

                Ok(map_product_type_row(row)?)
            })
            .await;

        result.map_err(map_transaction_error)
    }

    async fn activate(
        &self,
        product_type: ProductType,
        expected_updated_at: DateTime<Utc>,
    ) -> Result<ProductType, ProductTypeRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_pool_error)?;

        let result = conn
            .transaction::<_, TransactionError, _>(async |conn| {
                let product_type_id = product_type.id().value();

                // Lock order (the protocol used across features):
                // product type row first, then attribute rows in
                // id order. Attach/detach take the type lock
                // first; attribute lifecycle updates take the
                // attribute lock; product/variant creation takes
                // the type lock before attribute locks. Holding
                // both locks makes the links, attribute states and
                // the status transition below one atomic step.
                let existing = product_types::table
                    .find(product_type_id)
                    .for_update()
                    .select(ProductTypeRow::as_select())
                    .first::<ProductTypeRow>(conn)
                    .await
                    .optional()?;

                let Some(existing) = existing else {
                    return Err(ProductTypeRepositoryError::NotFound.into());
                };

                if existing.updated_at != expected_updated_at {
                    return Err(ProductTypeRepositoryError::Conflict.into());
                }

                // Re-read the current links under the type lock:
                // a list loaded before this transaction could be
                // stale (concurrent attach/detach either committed
                // before this lock and is visible here, or waits
                // for this lock and cannot affect the validated
                // set).
                let links = product_type_attributes::table
                    .filter(product_type_attributes::product_type_id.eq(product_type_id))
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
                    .await?;

                validate_linked_attributes(conn, &links).await?;

                // PostgreSQL timestamps have microsecond precision. Advance the
                // persisted token by at least one microsecond so two successful
                // writes can never share the same optimistic-lock version.
                let updated_at = std::cmp::max(
                    product_type.updated_at(),
                    existing.updated_at + Duration::microseconds(1),
                );

                diesel::update(product_types::table.find(product_type_id))
                    .set((
                        product_types::title_fa.eq(product_type.title_fa().as_str().to_owned()),
                        product_types::title_en.eq(product_type.title_en().as_str().to_owned()),
                        product_types::description
                            .eq(product_type.description().map(str::to_owned)),
                        product_types::status
                            .eq(product_type_status_to_db(product_type.status()).to_owned()),
                        product_types::updated_at.eq(updated_at),
                    ))
                    .execute(conn)
                    .await?;

                let row = product_types::table
                    .find(product_type_id)
                    .select(ProductTypeRow::as_select())
                    .first::<ProductTypeRow>(conn)
                    .await?;

                Ok(map_product_type_row(row)?)
            })
            .await;

        result.map_err(map_transaction_error)
    }

    async fn find_by_id(
        &self,
        id: ProductTypeId,
    ) -> Result<Option<ProductType>, ProductTypeRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_pool_error)?;

        let result = conn
            .build_transaction()
            .repeatable_read()
            .read_only()
            .run::<_, TransactionError, _>(async |conn| {
                let row = product_types::table
                    .find(id.value())
                    .select(ProductTypeRow::as_select())
                    .first::<ProductTypeRow>(conn)
                    .await
                    .optional()?;

                let Some(row) = row else {
                    return Ok(None);
                };

                Ok(Some(map_product_type_row(row)?))
            })
            .await;

        result.map_err(map_transaction_error)
    }

    async fn find_by_code(
        &self,
        code: &ProductTypeCode,
    ) -> Result<Option<ProductType>, ProductTypeRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_pool_error)?;

        let result = conn
            .build_transaction()
            .repeatable_read()
            .read_only()
            .run::<_, TransactionError, _>(async |conn| {
                let row = product_types::table
                    .filter(product_types::code.eq(code.as_str()))
                    .select(ProductTypeRow::as_select())
                    .first::<ProductTypeRow>(conn)
                    .await
                    .optional()?;

                let Some(row) = row else {
                    return Ok(None);
                };

                Ok(Some(map_product_type_row(row)?))
            })
            .await;

        result.map_err(map_transaction_error)
    }

    async fn attach_attribute(
        &self,
        product_type_id: ProductTypeId,
        attribute_id: AttributeId,
        is_required: bool,
        is_variant_axis: bool,
    ) -> Result<(), ProductTypeRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_pool_error)?;

        let result = conn
            .transaction::<_, TransactionError, _>(async |conn| {
                // The product type row lock serializes attach/detach
                // against lifecycle transitions and variant
                // creation (which take the same lock first). The
                // status re-read under the lock rejects attaches to
                // an Archived type racing this transaction.
                let status = lock_product_type_status(conn, product_type_id).await?;

                if status == ProductTypeStatus::Archived {
                    return Err(ProductTypeRepositoryError::ProductTypeArchived.into());
                }

                // Variant existence is checked on this transaction's
                // own connection under the type lock (no second
                // pool checkout): variant creation takes the same
                // lock first, so the result is stable here.
                if is_variant_axis && has_variants_for_product_type(conn, product_type_id).await? {
                    return Err(ProductTypeRepositoryError::ProductTypeHasVariants.into());
                }

                diesel::insert_into(product_type_attributes::table)
                    .values((
                        product_type_attributes::product_type_id.eq(product_type_id.value()),
                        product_type_attributes::attribute_id.eq(attribute_id.value()),
                        product_type_attributes::created_at.eq(Utc::now()),
                        product_type_attributes::is_required.eq(is_required),
                        product_type_attributes::is_variant_axis.eq(is_variant_axis),
                    ))
                    .execute(conn)
                    .await?;

                Ok(())
            })
            .await;

        result.map_err(map_transaction_error)
    }

    async fn detach_attribute(
        &self,
        product_type_id: ProductTypeId,
        attribute_id: AttributeId,
    ) -> Result<(), ProductTypeRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_pool_error)?;

        let result = conn
            .transaction::<_, TransactionError, _>(async |conn| {
                let status = lock_product_type_status(conn, product_type_id).await?;

                if status == ProductTypeStatus::Archived {
                    return Err(ProductTypeRepositoryError::ProductTypeArchived.into());
                }

                // The axis flag is read under the type lock so the
                // D-D guard decision matches the committed state.
                let is_variant_axis = product_type_attributes::table
                    .filter(product_type_attributes::product_type_id.eq(product_type_id.value()))
                    .filter(product_type_attributes::attribute_id.eq(attribute_id.value()))
                    .select(product_type_attributes::is_variant_axis)
                    .first::<bool>(conn)
                    .await
                    .optional()?
                    .ok_or(ProductTypeRepositoryError::AttributeLinkNotFound)?;

                // Same-connection variant-existence check under the
                // type lock (see attach_attribute).
                if is_variant_axis && has_variants_for_product_type(conn, product_type_id).await? {
                    return Err(ProductTypeRepositoryError::ProductTypeHasVariants.into());
                }

                diesel::delete(
                    product_type_attributes::table
                        .filter(
                            product_type_attributes::product_type_id.eq(product_type_id.value()),
                        )
                        .filter(product_type_attributes::attribute_id.eq(attribute_id.value())),
                )
                .execute(conn)
                .await?;

                Ok(())
            })
            .await;

        result.map_err(map_transaction_error)
    }

    async fn list_attribute_links(
        &self,
        product_type_id: ProductTypeId,
    ) -> Result<Vec<ProductTypeAttributeLink>, ProductTypeRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_pool_error)?;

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
            .load::<(Uuid, bool, bool)>(&mut conn)
            .await
            .map_err(map_diesel_error)?;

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

/// Locks every linked attribute row (in id order, for a
/// deterministic lock order) on the caller's transaction
/// connection and revalidates the activation policy against the
/// locked rows: a missing or archived linked attribute always
/// blocks; a required or variant-axis attribute must be active;
/// a variant-axis attribute must be select; an optional non-axis
/// draft attribute may remain linked. The caller holds the
/// product type row lock, so the link set cannot change while
/// the attribute locks are taken; attribute lifecycle updates
/// take the attribute row lock first, so they either committed
/// before this read (and are seen) or wait for it.
async fn validate_linked_attributes(
    conn: &mut diesel_async::AsyncPgConnection,
    links: &[(Uuid, bool, bool)],
) -> Result<(), TransactionError> {
    if links.is_empty() {
        return Ok(());
    }

    let mut attribute_ids: Vec<Uuid> = links
        .iter()
        .map(|(attribute_id, _, _)| *attribute_id)
        .collect();
    attribute_ids.sort_unstable();
    attribute_ids.dedup();

    let locked_attributes = attributes::table
        .select((attributes::id, attributes::status, attributes::data_type))
        .filter(attributes::id.eq_any(&attribute_ids))
        .order(attributes::id.asc())
        .for_update()
        .load::<(Uuid, String, String)>(conn)
        .await?;

    let attribute_by_id: std::collections::HashMap<Uuid, (&str, &str)> = locked_attributes
        .iter()
        .map(|(id, status, data_type)| (*id, (status.as_str(), data_type.as_str())))
        .collect();

    for (attribute_id, is_required, is_variant_axis) in links {
        let Some((status, data_type)) = attribute_by_id.get(attribute_id) else {
            return Err(ProductTypeRepositoryError::LinkedAttributeNotFound.into());
        };

        match *status {
            "draft" | "active" | "archived" => {}
            other => {
                return Err(ProductTypeRepositoryError::InvalidStoredData(format!(
                    "unknown attribute status '{other}'"
                ))
                .into());
            }
        }

        let must_be_active = *is_variant_axis || *is_required;

        if *status == "archived" || (must_be_active && *status != "active") {
            return Err(ProductTypeRepositoryError::LinkedAttributeNotActive.into());
        }

        if *is_variant_axis && *data_type != "select" {
            return Err(ProductTypeRepositoryError::VariantAxisRequiresSelectAttribute.into());
        }
    }

    Ok(())
}

/// Whether any product of this type already has variants, read on
/// the caller's transaction connection. The caller holds the
/// product type row lock, which variant creation also takes
/// first, so the answer cannot change mid-transaction.
async fn has_variants_for_product_type(
    conn: &mut diesel_async::AsyncPgConnection,
    product_type_id: ProductTypeId,
) -> Result<bool, TransactionError> {
    diesel::select(diesel::dsl::exists(
        product_variants::table
            .inner_join(products::table)
            .filter(products::product_type_id.eq(product_type_id.value())),
    ))
    .get_result::<bool>(conn)
    .await
    .map_err(TransactionError::from)
}

/// Locks the product type row (`FOR UPDATE`) and returns its
/// current status. Missing row -> `NotFound` (a deleted type has
/// no links); unparseable stored status -> `InvalidStoredData`.
async fn lock_product_type_status(
    conn: &mut diesel_async::AsyncPgConnection,
    product_type_id: ProductTypeId,
) -> Result<ProductTypeStatus, TransactionError> {
    let stored = product_types::table
        .find(product_type_id.value())
        .for_update()
        .select(product_types::status)
        .first::<String>(conn)
        .await
        .optional()?
        .ok_or(ProductTypeRepositoryError::NotFound)?;

    product_type_status_from_db(&stored).map_err(|error| {
        TransactionError::Repository(ProductTypeRepositoryError::InvalidStoredData(
            error.to_string(),
        ))
    })
}

#[derive(Debug, thiserror::Error)]
enum TransactionError {
    #[error(transparent)]
    Diesel(#[from] diesel::result::Error),

    #[error(transparent)]
    Repository(#[from] ProductTypeRepositoryError),
}

impl From<ProductTypeError> for TransactionError {
    fn from(error: ProductTypeError) -> Self {
        Self::Repository(error.into())
    }
}

fn map_transaction_error(error: TransactionError) -> ProductTypeRepositoryError {
    match error {
        TransactionError::Diesel(error) => map_diesel_error(error),
        TransactionError::Repository(error) => error,
    }
}

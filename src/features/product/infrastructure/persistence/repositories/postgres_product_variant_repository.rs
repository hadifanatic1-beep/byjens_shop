use std::collections::{HashMap, HashSet};

use async_trait::async_trait;
use chrono::{Duration, Utc};
use diesel::prelude::*;
use diesel_async::{AsyncConnection, AsyncPgConnection, RunQueryDsl};
use uuid::Uuid;

use crate::{
    features::product::{
        application::ports::{ProductVariantRepository, ProductVariantRepositoryError},
        domain::{
            ProductId, ProductVariant, ProductVariantId, SellableItem, SellableItemId,
            SellableItemOwner,
        },
        infrastructure::persistence::{
            lifecycle_outbox::enqueue_sellable_item_lifecycle,
            mapping::{map_product_variant_rows, map_variant_diesel_error},
            models::{NewSellableItemRow, ProductVariantRow, VariantAttributeOptionRow},
        },
    },
    schema::{
        attribute_options, attributes, product_attribute_values, product_type_attributes,
        product_types, product_variants, products, sellable_items, variant_attribute_options,
    },
    shared::{
        database::DbPool,
        kernel::{AttributeId, AttributeOptionId, ProductTypeId},
    },
};

#[derive(Clone)]
pub struct PostgresProductVariantRepository {
    pool: DbPool,
}

impl PostgresProductVariantRepository {
    pub fn new(pool: DbPool) -> Self {
        Self { pool }
    }
}

fn map_pool_error(
    error: diesel_async::pooled_connection::deadpool::PoolError,
) -> ProductVariantRepositoryError {
    tracing::error!("Failed to get database connection: {error}");
    ProductVariantRepositoryError::Storage(Box::new(error))
}

#[derive(Debug, thiserror::Error)]
enum TransactionError {
    #[error(transparent)]
    Diesel(#[from] diesel::result::Error),

    #[error(transparent)]
    Repository(#[from] ProductVariantRepositoryError),
}

fn map_transaction_error(error: TransactionError) -> ProductVariantRepositoryError {
    match error {
        TransactionError::Diesel(error) => map_variant_diesel_error(error),
        TransactionError::Repository(error) => error,
    }
}

/// Locks every combination attribute row (in id order, for a
/// deterministic lock order) on the caller's transaction
/// connection and revalidates lifecycle: each attribute must
/// exist and be active, and each option must belong to its
/// attribute and be active. Holding the attribute row lock
/// serializes against attribute updates (which rewrite options
/// under the same lock), so the option rows read afterwards are
/// stable.
async fn validate_combination_references(
    conn: &mut AsyncPgConnection,
    references: &[(AttributeId, AttributeOptionId)],
) -> Result<(), TransactionError> {
    if references.is_empty() {
        return Ok(());
    }

    let mut attribute_uuids: Vec<Uuid> = references
        .iter()
        .map(|(attribute_id, _)| attribute_id.value())
        .collect();
    attribute_uuids.sort_unstable();
    attribute_uuids.dedup();

    let locked_statuses = attributes::table
        .select((attributes::id, attributes::status))
        .filter(attributes::id.eq_any(&attribute_uuids))
        .order(attributes::id.asc())
        .for_update()
        .load::<(Uuid, String)>(conn)
        .await?;

    let status_by_id: HashMap<Uuid, &str> = locked_statuses
        .iter()
        .map(|(id, status)| (*id, status.as_str()))
        .collect();

    for (attribute_id, _) in references {
        match status_by_id.get(&attribute_id.value()) {
            None => {
                return Err(ProductVariantRepositoryError::AttributeNotFound.into());
            }
            Some(status) if *status != "active" => {
                return Err(ProductVariantRepositoryError::AttributeNotActive.into());
            }
            Some(_) => {}
        }
    }

    let option_rows = attribute_options::table
        .select((
            attribute_options::attribute_id,
            attribute_options::id,
            attribute_options::is_active,
        ))
        .filter(attribute_options::attribute_id.eq_any(&attribute_uuids))
        .load::<(Uuid, Uuid, bool)>(conn)
        .await?;

    for (attribute_id, option_id) in references {
        let row = option_rows
            .iter()
            .find(|(attr, id, _)| *attr == attribute_id.value() && *id == option_id.value());

        match row {
            None => {
                return Err(ProductVariantRepositoryError::AttributeOptionNotFound.into());
            }
            Some((_, _, is_active)) if !*is_active => {
                return Err(ProductVariantRepositoryError::AttributeOptionNotActive.into());
            }
            Some(_) => {}
        }
    }

    Ok(())
}

#[async_trait]
impl ProductVariantRepository for PostgresProductVariantRepository {
    async fn insert(&self, variant: ProductVariant) -> Result<(), ProductVariantRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_pool_error)?;

        let product_id = variant.product_id();
        let product_type_id = products::table
            .find(product_id.value())
            .select(products::product_type_id)
            .first::<Uuid>(&mut conn)
            .await
            .map_err(map_variant_diesel_error)
            .map(ProductTypeId::from_uuid)?;

        let result = conn
            .transaction::<_, TransactionError, _>(async |conn| {
                // Lock order (Phase D protocol): product type row
                // first, then the product row. Axis configuration
                // changes and lifecycle transitions serialize on the
                // same type-row lock, so the status and links read
                // on this connection below are stable for the rest
                // of this transaction — no second pool checkout.
                let (_, type_status) = product_types::table
                    .find(product_type_id.value())
                    .for_update()
                    .select((product_types::id, product_types::status))
                    .first::<(Uuid, String)>(conn)
                    .await
                    .optional()?
                    .ok_or(ProductVariantRepositoryError::Storage(
                        "Product type row disappeared during variant creation".into(),
                    ))?;

                let (_, stored_stock_quantity) = products::table
                    .find(product_id.value())
                    .for_update()
                    .select((products::id, products::stock_quantity))
                    .first::<(Uuid, i64)>(conn)
                    .await
                    .optional()?
                    .ok_or(ProductVariantRepositoryError::NotFound)?;

                if type_status != "active" {
                    return Err(ProductVariantRepositoryError::ProductTypeNotActive.into());
                }

                let links = product_type_attributes::table
                    .filter(product_type_attributes::product_type_id.eq(product_type_id.value()))
                    .select((
                        product_type_attributes::attribute_id,
                        product_type_attributes::is_variant_axis,
                    ))
                    .load::<(Uuid, bool)>(conn)
                    .await?;

                let axis_ids: HashSet<AttributeId> = links
                    .into_iter()
                    .filter(|(_, is_variant_axis)| *is_variant_axis)
                    .map(|(attribute_id, _)| AttributeId::from_uuid(attribute_id))
                    .collect();

                let combination_attribute_ids: HashSet<_> = variant
                    .combination()
                    .iter()
                    .map(|option| option.attribute_id)
                    .collect();

                if axis_ids.is_empty() || axis_ids != combination_attribute_ids {
                    return Err(ProductVariantRepositoryError::VariantAxesChanged.into());
                }

                // D-A: a Simple product that still carries
                // product-level axis values must not silently become
                // Variable. Checked on stored rows under the product
                // lock — the authoritative recheck behind the
                // use-case fast-path check.
                let axis_uuids: Vec<Uuid> = axis_ids.iter().map(|id| id.value()).collect();
                let stored_axis_values = product_attribute_values::table
                    .filter(product_attribute_values::product_id.eq(product_id.value()))
                    .filter(product_attribute_values::attribute_id.eq_any(&axis_uuids))
                    .count()
                    .get_result::<i64>(conn)
                    .await?;

                if stored_axis_values > 0 {
                    return Err(ProductVariantRepositoryError::ProductHasAxisValues.into());
                }

                // Existing-variant count under the product lock
                // (all variant creation/deletion serializes on
                // it): it decides both the first-variant stock
                // guard below and the sellable item transition.
                let existing_variants = product_variants::table
                    .filter(product_variants::product_id.eq(product_id.value()))
                    .count()
                    .get_result::<i64>(conn)
                    .await?;

                // First-variant stock guard: becoming Variable must
                // not strand positive product-level stock, which
                // variant-level operations would silently ignore.
                // Stock is never transferred automatically.
                if stored_stock_quantity > 0 && existing_variants == 0 {
                    return Err(ProductVariantRepositoryError::ProductHasStock.into());
                }

                // §2: lock the combination attribute rows (in id
                // order) and revalidate attribute/option lifecycle
                // on this connection before writing references.
                let references: Vec<(AttributeId, AttributeOptionId)> = variant
                    .combination()
                    .iter()
                    .map(|option| (option.attribute_id, option.option_id))
                    .collect();

                validate_combination_references(conn, &references).await?;

                diesel::insert_into(product_variants::table)
                    .values((
                        product_variants::id.eq(variant.id().value()),
                        product_variants::product_id.eq(product_id.value()),
                        product_variants::sku.eq(variant.sku()),
                        product_variants::combination_key.eq(variant.combination_key()),
                        product_variants::price_minor.eq(variant.price_minor()),
                        product_variants::stock_quantity.eq(variant.stock_quantity()),
                        product_variants::created_at.eq(variant.created_at()),
                        product_variants::updated_at.eq(variant.updated_at()),
                    ))
                    .execute(conn)
                    .await?;

                let option_rows: Vec<_> = variant
                    .combination()
                    .iter()
                    .map(|option| {
                        (
                            variant_attribute_options::variant_id.eq(variant.id().value()),
                            variant_attribute_options::attribute_id.eq(option.attribute_id.value()),
                            variant_attribute_options::option_id.eq(option.option_id.value()),
                        )
                    })
                    .collect();

                if !option_rows.is_empty() {
                    diesel::insert_into(variant_attribute_options::table)
                        .values(&option_rows)
                        .execute(conn)
                        .await?;
                }

                // Sellable item cardinality, in the same
                // transaction: every variant owns exactly one
                // variant-level item, created with the variant.
                // When this is the first variant the product
                // becomes Variable, so its product-level item is
                // removed here too — the deferred cardinality
                // trigger judges the final state at commit.
                // Concurrent first-variant creates serialize on
                // the product row lock taken above, so exactly
                // one of them observes zero existing variants.
                let new_variant_sellable_item = NewSellableItemRow::from(&SellableItem::create(
                    SellableItemId::new(),
                    SellableItemOwner::ProductVariant(variant.id()),
                    variant.created_at(),
                ));

                diesel::insert_into(sellable_items::table)
                    .values(&new_variant_sellable_item)
                    .execute(conn)
                    .await?;

                enqueue_sellable_item_lifecycle(
                    conn,
                    new_variant_sellable_item.id,
                    1,
                    "registered",
                    variant.created_at(),
                )
                .await?;

                if existing_variants == 0 {
                    let product_sellable_id = sellable_items::table
                        .filter(sellable_items::product_id.eq(product_id.value()))
                        .select(sellable_items::id)
                        .first::<Uuid>(conn)
                        .await?;
                    enqueue_sellable_item_lifecycle(
                        conn,
                        product_sellable_id,
                        2,
                        "retired",
                        Utc::now(),
                    )
                    .await?;

                    diesel::delete(
                        sellable_items::table
                            .filter(sellable_items::product_id.eq(product_id.value())),
                    )
                    .execute(conn)
                    .await?;
                }

                Ok(())
            })
            .await;

        result.map_err(map_transaction_error)
    }

    async fn update(
        &self,
        variant: ProductVariant,
    ) -> Result<ProductVariant, ProductVariantRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_pool_error)?;

        let variant_id = variant.id();
        let product_id = variant.product_id();
        let now = Utc::now();

        let result = conn
            .transaction::<_, TransactionError, _>(async |conn| {
                // Lock order (Phase D protocol): product row first,
                // then the variant row. This serializes stock/price
                // updates against variant deletion (which takes the
                // same locks in the same order), so a stock update
                // can never slip between deletion's stock check and
                // its DELETE. The variant state is re-read under
                // the locks; the optimistic updated_at comparison
                // below still guards against stale copies.
                let _ = products::table
                    .find(product_id.value())
                    .for_update()
                    .select(products::id)
                    .first::<Uuid>(conn)
                    .await
                    .optional()?
                    .ok_or(ProductVariantRepositoryError::NotFound)?;

                let stored = product_variants::table
                    .find(variant_id.value())
                    .filter(product_variants::product_id.eq(product_id.value()))
                    .for_update()
                    .select(ProductVariantRow::as_select())
                    .first::<ProductVariantRow>(conn)
                    .await
                    .optional()?
                    .ok_or(ProductVariantRepositoryError::NotFound)?;

                // Compare at PostgreSQL's microsecond precision:
                // an aggregate that was not reloaded from the
                // database may carry nanosecond timestamps.
                if stored.updated_at.timestamp_micros() != variant.updated_at().timestamp_micros() {
                    return Err(ProductVariantRepositoryError::Conflict.into());
                }

                let updated_at = std::cmp::max(now, stored.updated_at + Duration::microseconds(1));

                let affected = diesel::update(
                    product_variants::table
                        .find(variant_id.value())
                        .filter(product_variants::product_id.eq(product_id.value()))
                        .filter(product_variants::updated_at.eq(stored.updated_at)),
                )
                .set((
                    product_variants::sku.eq(variant.sku()),
                    product_variants::price_minor.eq(variant.price_minor()),
                    product_variants::stock_quantity.eq(variant.stock_quantity()),
                    product_variants::updated_at.eq(updated_at),
                ))
                .execute(conn)
                .await?;

                if affected == 0 {
                    return Err(ProductVariantRepositoryError::Conflict.into());
                }

                load_variant(conn, variant_id.value()).await
            })
            .await;

        result.map_err(map_transaction_error)
    }

    async fn delete(
        &self,
        product_id: ProductId,
        variant_id: ProductVariantId,
    ) -> Result<(), ProductVariantRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_pool_error)?;

        let result = conn
            .transaction::<_, TransactionError, _>(async |conn| {
                // Lock order (Phase D protocol): product row first,
                // then the variant row — the same order variant
                // updates take. The stock check happens here, inside
                // the transaction and after both locks, re-reading
                // the current stock: a concurrent stock update
                // either committed before this read (and is seen) or
                // waits for the product lock (and then finds the
                // variant gone). Deleting the last variant returns
                // the product to Simple; no stock is transferred.
                // The variant's sellable item cascades with it,
                // and when no variants remain a new product-level
                // sellable item is created in this transaction so
                // the committed state satisfies the deferred
                // cardinality trigger.
                let _ = products::table
                    .find(product_id.value())
                    .for_update()
                    .select(products::id)
                    .first::<Uuid>(conn)
                    .await
                    .optional()?
                    .ok_or(ProductVariantRepositoryError::NotFound)?;

                let stock_quantity = product_variants::table
                    .find(variant_id.value())
                    .filter(product_variants::product_id.eq(product_id.value()))
                    .for_update()
                    .select(product_variants::stock_quantity)
                    .first::<i64>(conn)
                    .await
                    .optional()?
                    .ok_or(ProductVariantRepositoryError::NotFound)?;

                if stock_quantity > 0 {
                    return Err(ProductVariantRepositoryError::VariantHasStock.into());
                }

                let variant_sellable_id = sellable_items::table
                    .filter(sellable_items::product_variant_id.eq(variant_id.value()))
                    .select(sellable_items::id)
                    .first::<Uuid>(conn)
                    .await?;
                enqueue_sellable_item_lifecycle(
                    conn,
                    variant_sellable_id,
                    2,
                    "retired",
                    Utc::now(),
                )
                .await?;

                diesel::delete(
                    product_variants::table
                        .find(variant_id.value())
                        .filter(product_variants::product_id.eq(product_id.value())),
                )
                .execute(conn)
                .await?;

                let remaining_variants = product_variants::table
                    .filter(product_variants::product_id.eq(product_id.value()))
                    .count()
                    .get_result::<i64>(conn)
                    .await?;

                if remaining_variants == 0 {
                    let new_product_sellable_item =
                        NewSellableItemRow::from(&SellableItem::create(
                            SellableItemId::new(),
                            SellableItemOwner::Product(product_id),
                            Utc::now(),
                        ));

                    diesel::insert_into(sellable_items::table)
                        .values(&new_product_sellable_item)
                        .execute(conn)
                        .await?;
                    enqueue_sellable_item_lifecycle(
                        conn,
                        new_product_sellable_item.id,
                        1,
                        "registered",
                        new_product_sellable_item.created_at,
                    )
                    .await?;
                }

                Ok(())
            })
            .await;

        result.map_err(map_transaction_error)
    }

    async fn find_by_id(
        &self,
        product_id: ProductId,
        variant_id: ProductVariantId,
    ) -> Result<Option<ProductVariant>, ProductVariantRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_pool_error)?;

        let result = conn
            .build_transaction()
            .repeatable_read()
            .read_only()
            .run::<_, TransactionError, _>(async |conn| {
                let row = product_variants::table
                    .find(variant_id.value())
                    .filter(product_variants::product_id.eq(product_id.value()))
                    .select(ProductVariantRow::as_select())
                    .first::<ProductVariantRow>(conn)
                    .await
                    .optional()?;

                match row {
                    Some(row) => Ok(Some(load_variant_row(conn, row).await?)),
                    None => Ok(None),
                }
            })
            .await;

        result.map_err(map_transaction_error)
    }

    async fn list_by_product(
        &self,
        product_id: ProductId,
    ) -> Result<Vec<ProductVariant>, ProductVariantRepositoryError> {
        self.list_by_products(&[product_id]).await
    }

    async fn list_by_products(
        &self,
        product_ids: &[ProductId],
    ) -> Result<Vec<ProductVariant>, ProductVariantRepositoryError> {
        if product_ids.is_empty() {
            return Ok(Vec::new());
        }

        let mut conn = self.pool.get().await.map_err(map_pool_error)?;

        let ids: Vec<Uuid> = product_ids.iter().map(|id| id.value()).collect();

        let result = conn
            .build_transaction()
            .repeatable_read()
            .read_only()
            .run::<_, TransactionError, _>(async |conn| {
                let rows = product_variants::table
                    .filter(product_variants::product_id.eq_any(&ids))
                    .order((
                        product_variants::product_id.asc(),
                        product_variants::created_at.asc(),
                        product_variants::id.asc(),
                    ))
                    .select(ProductVariantRow::as_select())
                    .load::<ProductVariantRow>(conn)
                    .await?;

                load_variant_rows(conn, rows).await
            })
            .await;

        result.map_err(map_transaction_error)
    }

    async fn has_variants(
        &self,
        product_id: ProductId,
    ) -> Result<bool, ProductVariantRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_pool_error)?;

        let count = product_variants::table
            .filter(product_variants::product_id.eq(product_id.value()))
            .count()
            .get_result::<i64>(&mut conn)
            .await
            .map_err(map_variant_diesel_error)?;

        Ok(count > 0)
    }

    async fn has_variants_for_product_type(
        &self,
        product_type_id: ProductTypeId,
    ) -> Result<bool, ProductVariantRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_pool_error)?;

        let count = product_variants::table
            .inner_join(products::table)
            .filter(products::product_type_id.eq(product_type_id.value()))
            .count()
            .get_result::<i64>(&mut conn)
            .await
            .map_err(map_variant_diesel_error)?;

        Ok(count > 0)
    }
}

async fn load_variant(
    conn: &mut AsyncPgConnection,
    variant_id: Uuid,
) -> Result<ProductVariant, TransactionError> {
    let row = product_variants::table
        .find(variant_id)
        .select(ProductVariantRow::as_select())
        .first::<ProductVariantRow>(conn)
        .await?;

    load_variant_row(conn, row).await
}

async fn load_variant_row(
    conn: &mut AsyncPgConnection,
    row: ProductVariantRow,
) -> Result<ProductVariant, TransactionError> {
    let option_rows = variant_attribute_options::table
        .filter(variant_attribute_options::variant_id.eq(row.id))
        .order(variant_attribute_options::attribute_id.asc())
        .select(VariantAttributeOptionRow::as_select())
        .load::<VariantAttributeOptionRow>(conn)
        .await?;

    let mut variants = map_product_variant_rows(vec![row], option_rows)?;
    Ok(variants.pop().expect("one variant in, one variant out"))
}

async fn load_variant_rows(
    conn: &mut AsyncPgConnection,
    rows: Vec<ProductVariantRow>,
) -> Result<Vec<ProductVariant>, TransactionError> {
    if rows.is_empty() {
        return Ok(Vec::new());
    }

    let variant_ids: Vec<Uuid> = rows.iter().map(|row| row.id).collect();

    let option_rows = variant_attribute_options::table
        .filter(variant_attribute_options::variant_id.eq_any(&variant_ids))
        .order((
            variant_attribute_options::variant_id.asc(),
            variant_attribute_options::attribute_id.asc(),
        ))
        .select(VariantAttributeOptionRow::as_select())
        .load::<VariantAttributeOptionRow>(conn)
        .await?;

    Ok(map_product_variant_rows(rows, option_rows)?)
}

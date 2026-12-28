use std::collections::HashSet;

use async_trait::async_trait;
use chrono::{Duration, Utc};
use diesel::prelude::*;
use diesel_async::{AsyncConnection, AsyncPgConnection, RunQueryDsl};
use uuid::Uuid;

use crate::{
    features::product::{
        application::ports::{
            ProductTypeCatalog, ProductVariantRepository, ProductVariantRepositoryError,
        },
        domain::{ProductId, ProductVariant, ProductVariantId},
        infrastructure::persistence::{
            mapping::{map_product_variant_rows, map_variant_diesel_error},
            models::{ProductVariantRow, VariantAttributeOptionRow},
        },
    },
    schema::{
        product_attribute_values, product_types, product_variants, products,
        variant_attribute_options,
    },
    shared::{database::DbPool, kernel::ProductTypeId},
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

#[async_trait]
impl ProductVariantRepository for PostgresProductVariantRepository {
    async fn insert(
        &self,
        variant: ProductVariant,
        guard: std::sync::Arc<dyn ProductTypeCatalog>,
    ) -> Result<(), ProductVariantRepositoryError> {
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
                // same type-row lock, so the guard snapshot below is
                // stable for the rest of this transaction.
                let _ = product_types::table
                    .find(product_type_id.value())
                    .for_update()
                    .select(product_types::id)
                    .first::<Uuid>(conn)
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

                let snapshot = guard
                    .product_type_snapshot(product_type_id)
                    .await
                    .map_err(|error| ProductVariantRepositoryError::Storage(Box::new(error)))?
                    .ok_or(ProductVariantRepositoryError::Storage(
                        "Product type disappeared during variant creation".into(),
                    ))?;

                if !snapshot.status.is_active() {
                    return Err(ProductVariantRepositoryError::ProductTypeNotActive.into());
                }

                let axis_ids: HashSet<_> = snapshot
                    .attributes
                    .iter()
                    .filter(|link| link.is_variant_axis)
                    .map(|link| link.attribute_id)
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

                // First-variant stock guard: becoming Variable must
                // not strand positive product-level stock, which
                // variant-level operations would silently ignore.
                // The count is re-read under the product lock (all
                // variant creation/deletion serializes on it), and
                // stock is never transferred automatically.
                if stored_stock_quantity > 0 {
                    let existing_variants = product_variants::table
                        .filter(product_variants::product_id.eq(product_id.value()))
                        .count()
                        .get_result::<i64>(conn)
                        .await?;

                    if existing_variants == 0 {
                        return Err(ProductVariantRepositoryError::ProductHasStock.into());
                    }
                }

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

                diesel::delete(
                    product_variants::table
                        .find(variant_id.value())
                        .filter(product_variants::product_id.eq(product_id.value())),
                )
                .execute(conn)
                .await?;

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

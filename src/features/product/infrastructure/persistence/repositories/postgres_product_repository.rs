use std::collections::{HashMap, HashSet};

use async_trait::async_trait;
use chrono::Utc;
use diesel::{pg::Pg, prelude::*};
use diesel_async::{AsyncConnection, AsyncPgConnection, RunQueryDsl};
use uuid::Uuid;

use crate::{
    features::product::{
        application::{
            dtos::ProductListFilter,
            ports::{ProductRepository, ProductRepositoryError},
        },
        domain::{
            Product, ProductId, ProductSlug, SellableItem, SellableItemId, SellableItemOwner,
        },
        infrastructure::persistence::{
            lifecycle_outbox::enqueue_sellable_item_lifecycle,
            mapping::{
                map_diesel_error, map_pool_error, map_product_attribute_value_rows,
                map_product_image_rows, map_product_row, map_product_rows,
            },
            models::{
                NewProductAttributeValueRow, NewProductImageRow, NewProductRow, NewSellableItemRow,
                ProductAttributeValueRow, ProductCategoryRow, ProductImageRow, ProductRow,
            },
        },
    },
    schema::{
        attribute_options, attributes, product_attribute_values, product_categories,
        product_images, product_type_attributes, product_type_axis_config_versions, product_types,
        product_variants, products, sellable_items,
    },
    shared::{
        database::DbPool,
        kernel::{AttributeId, AttributeOptionId},
        pagination::PaginatedResult,
    },
};

#[derive(Clone)]
pub struct PostgresProductRepository {
    pool: DbPool,
}

impl PostgresProductRepository {
    pub fn new(pool: DbPool) -> Self {
        Self { pool }
    }
}

/// The product type facts read under its row lock inside a write
/// transaction.
struct LockedProductType {
    status: String,
    current_axis_config_version_id: Option<Uuid>,
    /// `(attribute_id, is_required, is_variant_axis)` link triples.
    links: Vec<(Uuid, bool, bool)>,
}

/// Locks the product type row (`FOR UPDATE`) on the caller's
/// transaction connection and reads its stored status, its current
/// published axis configuration version pointer, and its current
/// attribute links. The type row lock is the first lock of the
/// established protocol (type -> product -> attribute), and it is
/// also the lock axis configuration publication takes, so status,
/// pointer, and links read here are stable for the transaction: a
/// concurrent seal-and-publish either committed before this lock
/// (and is visible here) or waits for it.
async fn lock_product_type(
    conn: &mut AsyncPgConnection,
    product_type_id: Uuid,
) -> Result<LockedProductType, TransactionError> {
    let (status, current_axis_config_version_id) = product_types::table
        .find(product_type_id)
        .for_update()
        .select((
            product_types::status,
            product_types::current_axis_config_version_id,
        ))
        .first::<(String, Option<Uuid>)>(conn)
        .await
        .optional()?
        .ok_or(ProductRepositoryError::ProductTypeNotFound)?;

    let links = product_type_attributes::table
        .filter(product_type_attributes::product_type_id.eq(product_type_id))
        .select((
            product_type_attributes::attribute_id,
            product_type_attributes::is_required,
            product_type_attributes::is_variant_axis,
        ))
        .load::<(Uuid, bool, bool)>(conn)
        .await?;

    Ok(LockedProductType {
        status,
        current_axis_config_version_id,
        links,
    })
}

/// Locks every referenced attribute row (in id order, for a
/// deterministic lock order) on the caller's transaction
/// connection and revalidates attribute/option lifecycle: the
/// attribute must exist and be active, and every referenced
/// option must belong to its attribute and be active. Holding
/// the attribute row lock serializes against attribute updates
/// (which rewrite options under the same lock), so the option
/// rows read afterwards are stable. Unchanged historical values
/// must not be passed here — only new/changed references.
async fn validate_attribute_references(
    conn: &mut AsyncPgConnection,
    references: &[(AttributeId, Option<AttributeOptionId>)],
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
                return Err(ProductRepositoryError::AttributeNotFound.into());
            }
            Some(status) if *status != "active" => {
                return Err(ProductRepositoryError::AttributeNotActive.into());
            }
            Some(_) => {}
        }
    }

    if references.iter().any(|(_, option_id)| option_id.is_some()) {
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
            let Some(option_id) = option_id else {
                continue;
            };

            let row = option_rows
                .iter()
                .find(|(attr, id, _)| *attr == attribute_id.value() && *id == option_id.value());

            match row {
                None => {
                    return Err(ProductRepositoryError::AttributeOptionNotFound.into());
                }
                Some((_, _, is_active)) if !*is_active => {
                    return Err(ProductRepositoryError::AttributeOptionNotActive.into());
                }
                Some(_) => {}
            }
        }
    }

    Ok(())
}

#[async_trait]
impl ProductRepository for PostgresProductRepository {
    async fn insert(&self, product: Product) -> Result<(), ProductRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_pool_error)?;

        let product_id = product.id().value();

        let new_product = NewProductRow::from(&product);

        // A newly created product is Simple, so it owns exactly
        // one product-level sellable item. The item is inserted
        // in the same transaction as the product: the deferred
        // cardinality trigger would reject the commit without it.
        // Its timestamp is the product's creation time.
        let new_sellable_item = NewSellableItemRow::from(&SellableItem::create(
            SellableItemId::new(),
            SellableItemOwner::Product(product.id()),
            product.created_at(),
        ));

        let new_attribute_values: Vec<NewProductAttributeValueRow> = product
            .attribute_values()
            .iter()
            .map(|value| NewProductAttributeValueRow::for_product(product_id, value))
            .collect();

        let new_images: Vec<NewProductImageRow> = product
            .images()
            .iter()
            .enumerate()
            .map(|(index, image)| NewProductImageRow::for_product(product_id, image, index))
            .collect();

        // Membership rows share the product's creation timestamp;
        // reads order by (created_at, category_id), so category
        // order is by id, not insertion order (an explicit
        // sort_order would be needed to change that).
        let new_categories: Vec<_> = product
            .category_ids()
            .iter()
            .map(|category_id| {
                (
                    product_categories::product_id.eq(product_id),
                    product_categories::category_id.eq(category_id.value()),
                    product_categories::created_at.eq(product.created_at()),
                )
            })
            .collect();

        let product_type_id = product.product_type_id().value();
        let requested_axis_config_version_id = product.axis_config_version_id().value();
        let provided_attribute_ids: HashSet<Uuid> = product
            .attribute_values()
            .iter()
            .map(|value| value.attribute_id().value())
            .collect();
        let value_references: Vec<(AttributeId, Option<AttributeOptionId>)> = product
            .attribute_values()
            .iter()
            .map(|value| (value.attribute_id(), value.option_id()))
            .collect();

        let result = conn
            .transaction::<_, TransactionError, _>(async |conn| {
                // §1/§2 transactional revalidation on this
                // connection: lock the product type row first
                // (the established type -> product -> attribute
                // order), then re-read its status and links under
                // the lock. Concurrent lifecycle changes,
                // attach/detach, and variant creation serialize
                // on the same lock, so the configuration checked
                // here is the configuration the insert commits
                // against. Attribute/option lifecycle is then
                // revalidated under the attribute row locks.
                let locked_type = lock_product_type(conn, product_type_id).await?;

                if locked_type.status != "active" {
                    return Err(ProductRepositoryError::ProductTypeNotActive.into());
                }

                // Phase C: bind the product to the exact sealed axis
                // configuration version that is current right now,
                // under the same product type row lock that
                // seal-and-publish takes. The application selected its
                // version from an earlier snapshot; that snapshot is
                // authoritative only if the pointer still names it.
                let Some(current_axis_config_version_id) =
                    locked_type.current_axis_config_version_id
                else {
                    return Err(ProductRepositoryError::ProductTypeAxisConfigNotPublished.into());
                };

                if requested_axis_config_version_id != current_axis_config_version_id {
                    return Err(ProductRepositoryError::ProductTypeAxisConfigChanged.into());
                }

                // The target must be a sealed version owned by this
                // very product type. Same-type ownership is
                // additionally enforced by the composite FK and
                // sealed-ness by the deferred constraint trigger;
                // checking here produces the deterministic conflict
                // error before any row is written.
                let bound_version_status = product_type_axis_config_versions::table
                    .filter(product_type_axis_config_versions::product_type_id.eq(product_type_id))
                    .filter(
                        product_type_axis_config_versions::id.eq(current_axis_config_version_id),
                    )
                    .select(product_type_axis_config_versions::status)
                    .first::<String>(conn)
                    .await
                    .optional()?;

                if bound_version_status.as_deref() != Some("sealed") {
                    return Err(ProductRepositoryError::ProductTypeAxisConfigChanged.into());
                }

                let linked_ids: HashSet<Uuid> = locked_type
                    .links
                    .iter()
                    .map(|(attribute_id, _, _)| *attribute_id)
                    .collect();

                if !provided_attribute_ids.is_subset(&linked_ids) {
                    return Err(ProductRepositoryError::AttributeNotAllowedForProductType.into());
                }

                let required_missing =
                    locked_type
                        .links
                        .iter()
                        .any(|(attribute_id, is_required, is_axis)| {
                            *is_required
                                && !*is_axis
                                && !provided_attribute_ids.contains(attribute_id)
                        });

                if required_missing {
                    return Err(ProductRepositoryError::RequiredAttributesMissing.into());
                }

                validate_attribute_references(conn, &value_references).await?;

                diesel::insert_into(products::table)
                    .values(&new_product)
                    .execute(conn)
                    .await?;

                diesel::insert_into(sellable_items::table)
                    .values(&new_sellable_item)
                    .execute(conn)
                    .await?;

                enqueue_sellable_item_lifecycle(
                    conn,
                    new_sellable_item.id,
                    1,
                    "registered",
                    product.created_at(),
                )
                .await?;

                if !new_images.is_empty() {
                    diesel::insert_into(product_images::table)
                        .values(&new_images)
                        .execute(conn)
                        .await?;
                }

                if !new_attribute_values.is_empty() {
                    diesel::insert_into(product_attribute_values::table)
                        .values(&new_attribute_values)
                        .execute(conn)
                        .await?;
                }

                if !new_categories.is_empty() {
                    diesel::insert_into(product_categories::table)
                        .values(&new_categories)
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

    async fn update(
        &self,
        product: Product,
        variant_axis_ids: &[AttributeId],
    ) -> Result<(Product, bool), ProductRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_pool_error)?;

        let product_id = product.id().value();
        let now = Utc::now();

        // The product's type never changes (no update path writes
        // it), so it can be read before the transaction to take
        // the type-row lock first inside it.
        let product_type_id = products::table
            .find(product_id)
            .select(products::product_type_id)
            .first::<Uuid>(&mut conn)
            .await
            .map_err(map_diesel_error)?;

        let result = conn
            .transaction::<_, TransactionError, _>(async |conn| {
                // Lock order (Phase D protocol): product type row
                // first, then the product row — the same order
                // product and variant creation take. Taking the
                // type lock here too serializes link changes
                // (attach/detach take it) against the changed-value
                // revalidation below. The type's status is not
                // re-checked: details updates on existing products
                // stay allowed for archived types, as before.
                let locked_type = lock_product_type(conn, product_type_id).await?;

                // Lock the product row next (Phase D protocol): this
                // serializes the update against first-variant
                // creation and last-variant deletion, then re-read
                // the stored price/stock/currency under the lock.
                let Some((stored_price, stored_currency, stored_stock)) = products::table
                    .find(product_id)
                    .for_update()
                    .select((
                        products::price_minor,
                        products::currency,
                        products::stock_quantity,
                    ))
                    .first::<(i64, String, i64)>(conn)
                    .await
                    .optional()?
                else {
                    return Err(ProductRepositoryError::NotFound.into());
                };

                let has_variants = diesel::select(diesel::dsl::exists(
                    product_variants::table.filter(product_variants::product_id.eq(product_id)),
                ))
                .get_result::<bool>(conn)
                .await?;

                if has_variants {
                    // I1: price/stock/currency live on the variants.
                    if product.price_minor() != stored_price
                        || product.currency() != stored_currency.as_str()
                        || product.stock_quantity() != stored_stock
                    {
                        return Err(ProductRepositoryError::ProductIsVariable.into());
                    }

                    // I2: axis values live on the variants.
                    let axis_ids: std::collections::HashSet<AttributeId> =
                        variant_axis_ids.iter().copied().collect();
                    if product
                        .attribute_values()
                        .iter()
                        .any(|value| axis_ids.contains(&value.attribute_id()))
                    {
                        return Err(ProductRepositoryError::ProductIsVariable.into());
                    }
                }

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
                    products::price_minor.eq(product.price_minor()),
                    products::currency.eq(product.currency()),
                    products::stock_quantity.eq(product.stock_quantity()),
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

                // §2: revalidate only values that are new or
                // changed relative to the stored rows (read here
                // under the product lock), under their attribute
                // row locks. Unchanged values keep their historical
                // references even if the attribute was archived in
                // the meantime, so unrelated edits stay possible.
                let stored_values = product_attribute_values::table
                    .filter(product_attribute_values::product_id.eq(product_id))
                    .select((
                        product_attribute_values::attribute_id,
                        product_attribute_values::option_id,
                        product_attribute_values::value,
                    ))
                    .load::<(Uuid, Option<Uuid>, Option<String>)>(conn)
                    .await?;

                let stored_set: HashSet<(Uuid, Option<Uuid>, Option<String>)> =
                    stored_values.into_iter().collect();

                let changed_references: Vec<(AttributeId, Option<AttributeOptionId>)> = product
                    .attribute_values()
                    .iter()
                    .filter(|value| {
                        !stored_set.contains(&(
                            value.attribute_id().value(),
                            value.option_id().map(|id| id.value()),
                            value.value().map(str::to_owned),
                        ))
                    })
                    .map(|value| (value.attribute_id(), value.option_id()))
                    .collect();

                if !changed_references.is_empty() {
                    let linked_ids: HashSet<Uuid> = locked_type
                        .links
                        .iter()
                        .map(|(attribute_id, _, _)| *attribute_id)
                        .collect();

                    if changed_references
                        .iter()
                        .any(|(attribute_id, _)| !linked_ids.contains(&attribute_id.value()))
                    {
                        return Err(
                            ProductRepositoryError::AttributeNotAllowedForProductType.into()
                        );
                    }

                    validate_attribute_references(conn, &changed_references).await?;
                }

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

                diesel::delete(
                    product_images::table.filter(product_images::product_id.eq(product_id)),
                )
                .execute(conn)
                .await?;

                let new_images: Vec<NewProductImageRow> = product
                    .images()
                    .iter()
                    .enumerate()
                    .map(|(index, image)| NewProductImageRow::for_product(product_id, image, index))
                    .collect();

                if !new_images.is_empty() {
                    diesel::insert_into(product_images::table)
                        .values(&new_images)
                        .execute(conn)
                        .await?;
                }

                // Category memberships are replaced wholesale (and
                // atomically with the rest of the update): delete the
                // old set, then insert the new one. A nonexistent
                // category id fails the FK and rolls everything back.
                diesel::delete(
                    product_categories::table.filter(product_categories::product_id.eq(product_id)),
                )
                .execute(conn)
                .await?;

                let new_categories: Vec<_> = product
                    .category_ids()
                    .iter()
                    .map(|category_id| {
                        (
                            product_categories::product_id.eq(product_id),
                            product_categories::category_id.eq(category_id.value()),
                            product_categories::created_at.eq(now),
                        )
                    })
                    .collect();

                if !new_categories.is_empty() {
                    diesel::insert_into(product_categories::table)
                        .values(&new_categories)
                        .execute(conn)
                        .await?;
                }

                let updated_product = load_product(conn, updated).await?;

                // `has_variants` was read above on this
                // connection, after the product row lock was
                // taken and before commit; variant creation and
                // deletion both serialize on that lock, so the
                // flag is still accurate at the commit point —
                // the linearization point for ProductMode.
                Ok((updated_product, has_variants))
            })
            .await;

        result.map_err(map_transaction_error)
    }

    async fn delete(&self, id: ProductId) -> Result<(), ProductRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_pool_error)?;

        let result = conn
            .transaction::<_, TransactionError, _>(async |conn| {
                // Stock guard under the established lock order:
                // product row first, then variant rows — the same
                // order variant updates/deletes take. Current stock
                // is re-read under the locks, so a concurrent stock
                // update either committed before this read (and is
                // seen) or waits for the product lock. The product
                // row is deleted (cascading variants, their
                // sellable items, the product-level sellable item,
                // attribute values, category memberships, and
                // images) only when every stock is zero. The
                // deferred cardinality trigger skips products
                // that no longer exist at commit.
                let stored_stock_quantity = products::table
                    .find(id.value())
                    .for_update()
                    .select(products::stock_quantity)
                    .first::<i64>(conn)
                    .await
                    .optional()?
                    .ok_or(ProductRepositoryError::NotFound)?;

                let variant_stock_quantities = product_variants::table
                    .filter(product_variants::product_id.eq(id.value()))
                    .for_update()
                    .select(product_variants::stock_quantity)
                    .load::<i64>(conn)
                    .await?;

                // Defensive: reject on product-level stock even for
                // a Variable product (legacy rows may carry stranded
                // product stock), or on any positive variant stock.
                let has_stock = stored_stock_quantity > 0
                    || variant_stock_quantities.iter().any(|stock| *stock > 0);

                if has_stock {
                    return Err(ProductRepositoryError::ProductHasStock.into());
                }

                // Capture all Product-owned sellable identities before
                // cascading deletion, then persist their retirement facts
                // independently in the Product outbox.
                let variant_ids = product_variants::table
                    .filter(product_variants::product_id.eq(id.value()))
                    .select(product_variants::id)
                    .load::<Uuid>(conn)
                    .await?;
                let mut sellable_ids = sellable_items::table
                    .filter(sellable_items::product_id.eq(id.value()))
                    .select(sellable_items::id)
                    .load::<Uuid>(conn)
                    .await?;
                if !variant_ids.is_empty() {
                    let variant_sellable_ids = sellable_items::table
                        .filter(sellable_items::product_variant_id.eq_any(&variant_ids))
                        .select(sellable_items::id)
                        .load::<Uuid>(conn)
                        .await?;
                    sellable_ids.extend(variant_sellable_ids);
                }
                for sellable_id in sellable_ids {
                    enqueue_sellable_item_lifecycle(
                        conn,
                        sellable_id,
                        2,
                        "retired",
                        Utc::now(),
                    )
                    .await?;
                }

                diesel::delete(products::table.find(id.value()))
                    .execute(conn)
                    .await?;

                Ok(())
            })
            .await;

        result.map_err(map_transaction_error)
    }

    async fn list(
        &self,
        filter: ProductListFilter,
    ) -> Result<PaginatedResult<Product>, ProductRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_pool_error)?;
        let pagination = filter.pagination;

        let result = conn
            .build_transaction()
            .repeatable_read()
            .read_only()
            .run::<_, TransactionError, _>(async |conn| {
                let total = filtered_query(&filter)
                    .count()
                    .get_result::<i64>(conn)
                    .await?;

                let rows = filtered_query(&filter)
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
                        .filter(product_attribute_values::product_id.eq_any(product_ids.clone()))
                        .order((
                            product_attribute_values::product_id.asc(),
                            product_attribute_values::attribute_id.asc(),
                        ))
                        .select(ProductAttributeValueRow::as_select())
                        .load::<ProductAttributeValueRow>(conn)
                        .await?
                };

                let category_rows = if product_ids.is_empty() {
                    Vec::new()
                } else {
                    product_categories::table
                        .filter(product_categories::product_id.eq_any(product_ids.clone()))
                        .order((
                            product_categories::product_id.asc(),
                            product_categories::created_at.asc(),
                            product_categories::category_id.asc(),
                        ))
                        .select((
                            product_categories::product_id,
                            product_categories::category_id,
                        ))
                        .load::<ProductCategoryRow>(conn)
                        .await?
                };

                let image_rows = if product_ids.is_empty() {
                    Vec::new()
                } else {
                    product_images::table
                        .filter(product_images::product_id.eq_any(product_ids))
                        .order((
                            product_images::product_id.asc(),
                            product_images::sort_order.asc(),
                        ))
                        .select(ProductImageRow::as_select())
                        .load::<ProductImageRow>(conn)
                        .await?
                };

                let items =
                    map_product_rows(rows, category_rows, attribute_value_rows, image_rows)?;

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

    let image_rows = product_images::table
        .filter(product_images::product_id.eq(row.id))
        .order(product_images::sort_order.asc())
        .select(ProductImageRow::as_select())
        .load::<ProductImageRow>(conn)
        .await
        .map_err(map_diesel_error)?;

    let images = map_product_image_rows(image_rows)?;

    let category_rows = product_categories::table
        .filter(product_categories::product_id.eq(row.id))
        .order((
            product_categories::created_at.asc(),
            product_categories::category_id.asc(),
        ))
        .select((
            product_categories::product_id,
            product_categories::category_id,
        ))
        .load::<ProductCategoryRow>(conn)
        .await
        .map_err(map_diesel_error)?;

    let categories = category_rows
        .into_iter()
        .map(|row| crate::shared::kernel::CategoryId::from_uuid(row.category_id))
        .collect();

    map_product_row(row, categories, attribute_values, images)
}

fn filtered_query<'a>(filter: &'a ProductListFilter) -> products::BoxedQuery<'a, Pg> {
    let mut query = products::table.into_boxed::<Pg>();

    if let Some(category_id) = filter.category_id {
        // Exact membership only: the product must have a junction
        // row for this category. Parent/child categories never match
        // implicitly.
        query = query.filter(diesel::dsl::exists(
            product_categories::table
                .filter(product_categories::product_id.eq(products::id))
                .filter(product_categories::category_id.eq(category_id.value())),
        ));
    }

    if let Some(search) = filter
        .search
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        let pattern = format!("%{}%", escape_like_pattern(search));

        query = query.filter(
            products::title_fa
                .ilike(pattern.clone())
                .or(products::title_en.ilike(pattern.clone()))
                .or(products::slug.ilike(pattern)),
        );
    }

    query
}

fn escape_like_pattern(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_")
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

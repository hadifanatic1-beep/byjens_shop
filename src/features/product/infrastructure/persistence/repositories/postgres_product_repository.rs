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
        domain::{Product, ProductId, ProductSlug},
        infrastructure::persistence::{
            mapping::{
                map_diesel_error, map_pool_error, map_product_attribute_value_rows,
                map_product_image_rows, map_product_row, map_product_rows,
            },
            models::{
                NewProductAttributeValueRow, NewProductImageRow, NewProductRow,
                ProductAttributeValueRow, ProductCategoryRow, ProductImageRow, ProductRow,
            },
        },
    },
    schema::{
        product_attribute_values, product_categories, product_images, product_variants, products,
    },
    shared::{database::DbPool, kernel::AttributeId, pagination::PaginatedResult},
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

        let result = conn
            .transaction::<_, TransactionError, _>(async |conn| {
                diesel::insert_into(products::table)
                    .values(&new_product)
                    .execute(conn)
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
    ) -> Result<Product, ProductRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_pool_error)?;

        let product_id = product.id().value();
        let now = Utc::now();

        let result = conn
            .transaction::<_, TransactionError, _>(async |conn| {
                // Lock the product row first (Phase D protocol): this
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

                Ok(updated_product)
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
                // row is deleted (cascading variants, attribute
                // values, category memberships, and images) only
                // when every stock is zero.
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

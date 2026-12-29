use std::collections::HashMap;

use crate::features::product::{
    application::{ProductDetails, ProductVariantDetails, enrich_product_variants},
    domain::{ProductId, ProductVariant},
    state::ProductState,
};
use crate::shared::http::error::ApiError;

/// Enriches domain variants with nested attribute/option details
/// in one batched catalog call (shared by the embedded-product
/// paths below and the standalone variant endpoints).
pub async fn enrich_variants(
    state: &ProductState,
    variants: Vec<ProductVariant>,
) -> Result<Vec<ProductVariantDetails>, ApiError> {
    enrich_product_variants(state.attribute_catalog.as_ref(), variants)
        .await
        .map_err(|source| {
            ApiError::internal_server_error().with_internal_detail(source.to_string())
        })
}

/// Enriches one variant with nested attribute/option details.
pub async fn enrich_variant(
    state: &ProductState,
    variant: ProductVariant,
) -> Result<ProductVariantDetails, ApiError> {
    Ok(enrich_variants(state, vec![variant])
        .await?
        .pop()
        .expect("one variant in, one enriched variant out"))
}

/// Batch-loads variants for one product (with nested option
/// details) and attaches them to its details, so the response
/// carries the derived mode and the embedded variants (empty for
/// Simple products).
pub async fn attach_product_variants(
    state: &ProductState,
    mut details: ProductDetails,
) -> Result<ProductDetails, ApiError> {
    let variants = state.list_product_variants.execute(details.id).await?;

    details.variants = enrich_variants(state, variants).await?;

    Ok(details)
}

/// Batch-loads variants for many products in a single query,
/// enriches them in one catalog batch, and attaches each
/// product's variants to its details.
pub async fn attach_variants_to_products(
    state: &ProductState,
    mut items: Vec<ProductDetails>,
) -> Result<Vec<ProductDetails>, ApiError> {
    let product_ids: Vec<ProductId> = items.iter().map(|item| item.id).collect();

    let variants = state
        .list_product_variants
        .execute_for_products(&product_ids)
        .await?;

    let variants = enrich_variants(state, variants).await?;

    let mut variants_by_product: HashMap<ProductId, Vec<ProductVariantDetails>> = HashMap::new();

    for variant in variants {
        variants_by_product
            .entry(variant.product_id)
            .or_default()
            .push(variant);
    }

    for item in &mut items {
        item.variants = variants_by_product.remove(&item.id).unwrap_or_default();
    }

    Ok(items)
}

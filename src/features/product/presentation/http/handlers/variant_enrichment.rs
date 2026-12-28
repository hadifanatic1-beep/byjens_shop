use std::collections::HashMap;

use crate::{
    features::product::{
        application::ProductDetails,
        domain::{ProductId, ProductVariant},
        state::ProductState,
    },
    shared::http::error::ApiError,
};

/// Batch-loads variants for one product and attaches them to its
/// details, so the response carries the derived mode and the
/// embedded variants (empty for Simple products).
pub async fn attach_product_variants(
    state: &ProductState,
    mut details: ProductDetails,
) -> Result<ProductDetails, ApiError> {
    let variants = state.list_product_variants.execute(details.id).await?;

    details.variants = variants;

    Ok(details)
}

/// Batch-loads variants for many products in a single query and
/// attaches each product's variants to its details.
pub async fn attach_variants_to_products(
    state: &ProductState,
    mut items: Vec<ProductDetails>,
) -> Result<Vec<ProductDetails>, ApiError> {
    let product_ids: Vec<ProductId> = items.iter().map(|item| item.id).collect();

    let variants = state
        .list_product_variants
        .execute_for_products(&product_ids)
        .await?;

    let mut variants_by_product: HashMap<ProductId, Vec<ProductVariant>> = HashMap::new();

    for variant in variants {
        variants_by_product
            .entry(variant.product_id())
            .or_default()
            .push(variant);
    }

    for item in &mut items {
        item.variants = variants_by_product.remove(&item.id).unwrap_or_default();
    }

    Ok(items)
}

mod create_product;
mod delete_product;
mod error_mapping;
mod get_product_by_id;
mod get_product_by_slug;
mod list_products;
mod remove_product_attribute_value;
mod set_product_attribute_value;
mod update_product_details;

pub use create_product::create_product;
pub use delete_product::delete_product;
pub use get_product_by_id::get_product_by_id;
pub use get_product_by_slug::get_product_by_slug;
pub use list_products::list_products;
pub use remove_product_attribute_value::remove_product_attribute_value;
pub use set_product_attribute_value::set_product_attribute_value;
pub use update_product_details::update_product_details;

use std::collections::{HashMap, HashSet};

use crate::{
    features::product::{
        application::ports::AttributeCatalogDetails,
        domain::{Product, ProductAttributeValue},
        state::ProductState,
    },
    shared::{http::error::ApiError, kernel::AttributeId},
};

/// Loads display details for every attribute referenced by the given
/// products (deduplicated, one catalog call), so handlers can return
/// enriched attribute values instead of bare ids. Attributes that no
/// longer exist are absent from the result and degrade to id-only
/// entries in the response.
pub(crate) async fn load_attribute_details(
    state: &ProductState,
    products: &[Product],
) -> Result<HashMap<AttributeId, AttributeCatalogDetails>, ApiError> {
    let attribute_ids: Vec<AttributeId> = products
        .iter()
        .flat_map(|product| {
            product
                .attribute_values()
                .iter()
                .map(ProductAttributeValue::attribute_id)
        })
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();

    if attribute_ids.is_empty() {
        return Ok(HashMap::new());
    }

    state
        .attribute_catalog
        .attribute_details(&attribute_ids)
        .await
        .map_err(|error| {
            ApiError::internal_server_error().with_internal_detail(error.to_string())
        })
}

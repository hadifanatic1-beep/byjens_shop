use garde::Validate;
use serde::Deserialize;

use crate::features::product::{
    application::UpdateProductVariantCommand,
    domain::{ProductId, ProductVariantId},
};

/// PATCH body for a variant. Every field is optional: missing
/// fields leave the variant unchanged. For `sku`, an explicit
/// `null` clears the SKU while a missing field keeps it.
#[derive(Debug, Default, Deserialize, Validate)]
pub struct UpdateProductVariantRequest {
    #[serde(default)]
    #[garde(skip)]
    pub sku: Option<Option<String>>,
    #[serde(default)]
    #[garde(skip)]
    pub price_minor: Option<i64>,
    #[serde(default)]
    #[garde(skip)]
    pub stock_quantity: Option<i64>,
}

impl UpdateProductVariantRequest {
    pub fn into_command(
        self,
        product_id: ProductId,
        variant_id: ProductVariantId,
    ) -> UpdateProductVariantCommand {
        UpdateProductVariantCommand {
            product_id,
            variant_id,
            sku: self.sku,
            price_minor: self.price_minor,
            stock_quantity: self.stock_quantity,
        }
    }
}

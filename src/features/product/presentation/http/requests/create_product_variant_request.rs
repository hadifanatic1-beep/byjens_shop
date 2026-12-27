use garde::Validate;
use serde::Deserialize;
use uuid::Uuid;

use crate::features::product::{
    application::CreateProductVariantCommand,
    domain::{ProductId, VariantAttributeOption},
};

#[derive(Debug, Deserialize, Validate)]
pub struct CreateProductVariantRequest {
    #[serde(default)]
    pub sku: Option<String>,
    pub price_minor: i64,
    pub stock_quantity: i64,
    pub options: Vec<ProductVariantOptionRequest>,
}

#[derive(Debug, Deserialize, Validate)]
pub struct ProductVariantOptionRequest {
    pub attribute_id: Uuid,
    pub option_id: Uuid,
}

impl CreateProductVariantRequest {
    pub fn into_command(self, product_id: ProductId) -> CreateProductVariantCommand {
        CreateProductVariantCommand {
            product_id,
            sku: self.sku,
            price_minor: self.price_minor,
            stock_quantity: self.stock_quantity,
            options: self
                .options
                .into_iter()
                .map(|option| VariantAttributeOption {
                    attribute_id: crate::shared::kernel::AttributeId::from_uuid(option.attribute_id),
                    option_id: crate::shared::kernel::AttributeOptionId::from_uuid(option.option_id),
                })
                .collect(),
        }
    }
}

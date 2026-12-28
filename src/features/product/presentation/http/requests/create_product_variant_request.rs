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
    #[garde(skip)]
    pub sku: Option<String>,
    #[garde(skip)]
    pub price_minor: i64,
    #[garde(skip)]
    pub stock_quantity: i64,
    #[garde(skip)]
    pub options: Vec<ProductVariantOptionRequest>,
}

#[derive(Debug, Deserialize, Validate)]
pub struct ProductVariantOptionRequest {
    #[garde(skip)]
    pub attribute_id: Uuid,
    #[garde(skip)]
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
                    attribute_id: crate::shared::kernel::AttributeId::from_uuid(
                        option.attribute_id,
                    ),
                    option_id: crate::shared::kernel::AttributeOptionId::from_uuid(
                        option.option_id,
                    ),
                })
                .collect(),
        }
    }
}

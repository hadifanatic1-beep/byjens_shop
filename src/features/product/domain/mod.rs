pub mod error;
pub mod product;
pub mod product_attribute_value;
pub mod product_image;
pub mod product_variant;
pub mod sellable_item;
pub mod value_objects;

#[cfg(test)]
mod tests;

pub use error::ProductError;
pub use product::Product;
pub use product_attribute_value::ProductAttributeValue;
pub use product_image::ProductImage;
pub use product_variant::{
    ProductVariant, VariantAttributeOption, canonical_combination_key, normalize_variant_sku,
};
pub use sellable_item::{SellableItem, SellableItemError, SellableItemOption};
pub use value_objects::{
    Currency, CurrencyError, InventoryPolicy, Money, MoneyError, ProductId, ProductSlug,
    ProductSlugError, ProductTitleEn, ProductTitleEnError, ProductTitleFa, ProductTitleFaError,
    ProductVariantId, SellableItemId, SellableItemStatus, Sku, SkuError,
};

pub mod error;
pub mod product;
pub mod product_attribute_value;
pub mod value_objects;

#[cfg(test)]
mod tests;

pub use error::ProductError;
pub use product::Product;
pub use product_attribute_value::ProductAttributeValue;
pub use value_objects::{
    ProductId, ProductSlug, ProductSlugError, ProductTitleEn, ProductTitleEnError, ProductTitleFa,
    ProductTitleFaError,
};

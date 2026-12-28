mod create_product_request;
mod create_product_variant_request;
mod list_products_query;
mod product_attribute_value_request;
mod product_image_request;
mod request_validations;
mod set_product_attribute_value_request;
mod update_product_details_request;
mod update_product_variant_request;

pub use create_product_request::CreateProductRequest;
pub use create_product_variant_request::{
    CreateProductVariantRequest, ProductVariantOptionRequest,
};
pub use list_products_query::ListProductsQuery;
pub use product_attribute_value_request::ProductAttributeValueRequest;
pub use product_image_request::ProductImageRequest;
pub use set_product_attribute_value_request::SetProductAttributeValueRequest;
pub use update_product_details_request::UpdateProductDetailsRequest;
pub use update_product_variant_request::UpdateProductVariantRequest;

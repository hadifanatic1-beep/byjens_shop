pub mod dtos;
pub mod ports;
pub mod use_cases;

pub use dtos::ProductAttributeValueInput;
pub use ports::{
    AttributeCatalog, AttributeCatalogError, AttributeOptionSnapshot, AttributeSnapshot,
    AttributeValueKind, ProductRepository, ProductRepositoryError,
};
pub use use_cases::{
    CreateProduct, CreateProductCommand, CreateProductError, DeleteProduct, DeleteProductError,
    GetProductById, GetProductByIdError, GetProductBySlug, GetProductBySlugError, ListProducts,
    ListProductsError, ProductAttributeValueValidationError, RemoveProductAttributeValue,
    RemoveProductAttributeValueCommand, RemoveProductAttributeValueError, SetProductAttributeValue,
    SetProductAttributeValueCommand, SetProductAttributeValueError, UpdateProductDetails,
    UpdateProductDetailsCommand, UpdateProductDetailsError,
};

#[cfg(test)]
pub use ports::{MockAttributeCatalog, MockProductRepository};

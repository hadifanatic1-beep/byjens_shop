pub mod dtos;
pub mod ports;
pub mod use_cases;

pub use dtos::{
    ProductAttributeDetails, ProductAttributeOptionDetails, ProductAttributeValueDetails,
    ProductAttributeValueInput, ProductDetails, ProductImageInput, ProductListFilter,
};
pub use ports::{
    AttributeCatalog, AttributeCatalogError, AttributeValueCandidate, AttributeValueRejection,
    ProductRepository, ProductRepositoryError, ProductTypeCatalog, ProductTypeCatalogError,
    ProductTypeSnapshot, ProductTypeStatus, ValidatedAttributeValue,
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
pub use ports::{MockAttributeCatalog, MockProductRepository, MockProductTypeCatalog};

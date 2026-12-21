pub mod ports;
pub mod use_cases;

pub use ports::{ProductRepository, ProductRepositoryError};
pub use use_cases::{
    CreateProduct, CreateProductCommand, CreateProductError, DeleteProduct, DeleteProductError,
    GetProductById, GetProductByIdError, GetProductBySlug, GetProductBySlugError, ListProducts,
    ListProductsError, UpdateProductDetails, UpdateProductDetailsCommand,
    UpdateProductDetailsError,
};

#[cfg(test)]
pub use ports::MockProductRepository;

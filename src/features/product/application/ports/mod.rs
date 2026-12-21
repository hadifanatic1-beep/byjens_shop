mod product_repository;

pub use product_repository::{ProductRepository, ProductRepositoryError};

#[cfg(test)]
pub use product_repository::MockProductRepository;

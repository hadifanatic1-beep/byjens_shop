mod attribute_catalog;
mod product_repository;

pub use attribute_catalog::{
    AttributeCatalog, AttributeCatalogDetails, AttributeCatalogError,
    AttributeCatalogOptionDetails, AttributeValueCandidate, AttributeValueRejection,
    ValidatedAttributeValue,
};
pub use product_repository::{ProductRepository, ProductRepositoryError};

#[cfg(test)]
pub use attribute_catalog::MockAttributeCatalog;
#[cfg(test)]
pub use product_repository::MockProductRepository;

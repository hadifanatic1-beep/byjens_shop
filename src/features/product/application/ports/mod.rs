mod attribute_catalog;
mod product_repository;
mod product_type_catalog;
mod product_variant_repository;

pub use attribute_catalog::{
    AttributeCatalog, AttributeCatalogDetails, AttributeCatalogError,
    AttributeCatalogOptionDetails, AttributeValueCandidate, AttributeValueRejection,
    ValidatedAttributeValue,
};
pub use product_repository::{ProductRepository, ProductRepositoryError};
pub use product_variant_repository::{
    ProductVariantRepository, ProductVariantRepositoryError,
};
pub use product_type_catalog::{
    ProductTypeAttributeLink, ProductTypeCatalog, ProductTypeCatalogError, ProductTypeSnapshot,
    ProductTypeStatus,
};

#[cfg(test)]
pub use attribute_catalog::MockAttributeCatalog;
#[cfg(test)]
pub use product_repository::MockProductRepository;
#[cfg(test)]
pub use product_variant_repository::MockProductVariantRepository;
#[cfg(test)]
pub use product_type_catalog::MockProductTypeCatalog;

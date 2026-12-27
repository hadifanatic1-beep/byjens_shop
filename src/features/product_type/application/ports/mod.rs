mod attribute_catalog;
mod product_type_read_repository;
mod product_type_repository;
mod product_variant_catalog;

pub use attribute_catalog::{
    AttributeCatalog, AttributeCatalogDetails, AttributeCatalogError, AttributeCatalogSnapshot,
    AttributeCatalogStatus,
};
pub use product_type_read_repository::{ProductTypeReadRepository, ProductTypeReadRepositoryError};
pub use product_type_repository::{ProductTypeRepository, ProductTypeRepositoryError};
pub use product_variant_catalog::{ProductVariantCatalog, ProductVariantCatalogError};

#[cfg(test)]
pub use attribute_catalog::MockAttributeCatalog;
#[cfg(test)]
pub use product_type_read_repository::MockProductTypeReadRepository;
#[cfg(test)]
pub use product_type_repository::MockProductTypeRepository;
#[cfg(test)]
pub use product_variant_catalog::MockProductVariantCatalog;

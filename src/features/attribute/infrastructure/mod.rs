pub mod attribute_catalog_adapter;
pub mod persistence;

pub use attribute_catalog_adapter::AttributeCatalogAdapter;
pub use persistence::repositories::{PostgresAttributeReadRepository, PostgresAttributeRepository};

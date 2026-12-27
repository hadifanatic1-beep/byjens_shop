mod category_repository;
mod product_type_catalog;

pub use category_repository::{CategoryRepository, CategoryRepositoryError};
pub use product_type_catalog::{
    CategoryAttributeDetails, CategoryAttributeOptionDetails, ProductTypeCatalog,
    ProductTypeCatalogError,
};

#[cfg(test)]
pub use category_repository::MockCategoryRepository;
#[cfg(test)]
pub use product_type_catalog::MockProductTypeCatalog;

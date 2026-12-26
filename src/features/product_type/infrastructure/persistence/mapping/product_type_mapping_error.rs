use thiserror::Error;

use crate::features::product_type::{
    application::ports::ProductTypeRepositoryError, domain::ProductTypeError,
};

#[derive(Debug, Error)]
pub enum ProductTypeMappingError {
    #[error("Invalid stored product type status: {0}")]
    InvalidStatus(String),

    #[error(transparent)]
    Domain(#[from] ProductTypeError),
}

impl From<ProductTypeMappingError> for ProductTypeRepositoryError {
    fn from(error: ProductTypeMappingError) -> Self {
        match error {
            ProductTypeMappingError::InvalidStatus(value) => Self::InvalidStoredData(value),
            ProductTypeMappingError::Domain(source) => Self::Domain(source),
        }
    }
}

pub fn map_product_type_mapping_error(
    error: ProductTypeMappingError,
) -> ProductTypeRepositoryError {
    error.into()
}

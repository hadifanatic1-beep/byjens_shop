use crate::features::attribute::{
    application::ports::AttributeRepositoryError, domain::AttributeError,
};

#[derive(Debug, thiserror::Error)]
pub enum AttributeMappingError {
    #[error("Invalid stored attribute status: {0}")]
    InvalidStatus(String),

    #[error("Invalid stored attribute data type: {0}")]
    InvalidDataType(String),

    #[error(transparent)]
    Domain(#[from] AttributeError),
}

pub fn map_attribute_mapping_error(error: AttributeMappingError) -> AttributeRepositoryError {
    tracing::error!(
        error = ?error,
        "Failed to reconstruct attribute from database"
    );

    AttributeRepositoryError::InvalidStoredData(error.to_string())
}

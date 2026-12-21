use diesel::result::{DatabaseErrorKind, Error as DieselError};

use crate::features::attribute::application::ports::{
    AttributeReadRepositoryError, AttributeRepositoryError,
};

pub fn map_diesel_error(error: DieselError) -> AttributeRepositoryError {
    match error {
        DieselError::DatabaseError(DatabaseErrorKind::UniqueViolation, info) => {
            match info.constraint_name() {
                Some("uq_attributes_code") => AttributeRepositoryError::DuplicateCode,

                Some("uq_attribute_options_code") => AttributeRepositoryError::DuplicateOptionCode,

                Some("uq_attribute_options_sort_order") => {
                    AttributeRepositoryError::DuplicateOptionSortOrder
                }

                _ => {
                    tracing::error!("Unexpected unique constraint violation");

                    AttributeRepositoryError::Storage(
                        "Unexpected unique constraint violation".into(),
                    )
                }
            }
        }

        DieselError::NotFound => AttributeRepositoryError::NotFound,

        other => {
            tracing::error!("Database operation failed: {other}");

            AttributeRepositoryError::Storage(Box::new(other))
        }
    }
}

pub fn map_attribute_read_storage_error(
    error: impl std::error::Error + Send + Sync + 'static,
) -> AttributeReadRepositoryError {
    AttributeReadRepositoryError::Storage(Box::new(error))
}

pub fn map_pool_error(
    error: diesel_async::pooled_connection::deadpool::PoolError,
) -> AttributeRepositoryError {
    tracing::error!("Failed to get database connection: {error}");

    AttributeRepositoryError::Storage(Box::new(error))
}

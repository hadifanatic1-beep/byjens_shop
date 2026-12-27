use diesel::result::{DatabaseErrorKind, Error as DieselError};

use crate::features::product_type::application::ports::{
    ProductTypeReadRepositoryError, ProductTypeRepositoryError,
};

pub fn map_diesel_error(error: DieselError) -> ProductTypeRepositoryError {
    match error {
        DieselError::DatabaseError(DatabaseErrorKind::UniqueViolation, info) => {
            match info.constraint_name() {
                Some("uq_product_types_code") => ProductTypeRepositoryError::DuplicateCode,

                Some("product_type_attributes_pkey") => {
                    ProductTypeRepositoryError::DuplicateAttributeLink
                }

                _ => {
                    tracing::error!("Unexpected unique constraint violation");

                    ProductTypeRepositoryError::Storage(
                        "Unexpected unique constraint violation".into(),
                    )
                }
            }
        }

        DieselError::DatabaseError(DatabaseErrorKind::ForeignKeyViolation, info) => {
            match info.constraint_name() {
                Some("fk_product_type_attributes_attribute") => {
                    ProductTypeRepositoryError::AttributeNotFound
                }

                Some("fk_product_type_attributes_product_type") => {
                    ProductTypeRepositoryError::NotFound
                }

                _ => {
                    tracing::error!(
                        constraint = ?info.constraint_name(),
                        "Foreign key constraint violation"
                    );

                    ProductTypeRepositoryError::Storage("Foreign key constraint violation".into())
                }
            }
        }

        DieselError::NotFound => ProductTypeRepositoryError::NotFound,

        other => {
            tracing::error!("Database operation failed: {other}");

            ProductTypeRepositoryError::Storage(Box::new(other))
        }
    }
}

pub fn map_pool_error(
    error: diesel_async::pooled_connection::deadpool::PoolError,
) -> ProductTypeRepositoryError {
    tracing::error!("Failed to get database connection: {error}");

    ProductTypeRepositoryError::Storage(Box::new(error))
}

pub fn map_read_storage_error(
    error: impl std::error::Error + Send + Sync + 'static,
) -> ProductTypeReadRepositoryError {
    ProductTypeReadRepositoryError::Storage(Box::new(error))
}

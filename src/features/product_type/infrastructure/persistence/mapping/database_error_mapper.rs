use diesel::result::{DatabaseErrorKind, Error as DieselError};

use crate::features::product_type::application::ports::{
    AxisConfigRepositoryError, ProductTypeReadRepositoryError, ProductTypeRepositoryError,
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

        DieselError::DatabaseError(DatabaseErrorKind::ForeignKeyViolation | DatabaseErrorKind::RestrictViolation, info) => {
            match info.constraint_name() {
                Some("fk_product_type_attributes_attribute") => {
                    ProductTypeRepositoryError::AttributeNotFound
                }

                Some("fk_product_type_attributes_product_type") => {
                    ProductTypeRepositoryError::NotFound
                }

                // A link referenced by an axis configuration
                // version can never be detached: axis history is
                // permanent. The RESTRICT foreign key from the
                // version axes is the enforcement; this mapping
                // turns it into a meaningful API error.
                Some("fk_product_type_axis_config_version_axes_link") => {
                    ProductTypeRepositoryError::AttributeReferencedByAxisConfig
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

pub fn map_axis_pool_error(
    error: diesel_async::pooled_connection::deadpool::PoolError,
) -> AxisConfigRepositoryError {
    tracing::error!("Failed to get database connection: {error}");

    AxisConfigRepositoryError::Storage(Box::new(error))
}

/// Maps Diesel errors from axis configuration writes. Constraint
/// names are the contract with the Phase B migration: the partial
/// one-draft index, the axes primary key, and the composite
/// link/version foreign keys each surface as a distinct domain
/// error. Anything else (including the sealed-immutability
/// trigger, which application-level checks should always
/// pre-empt) is logged and mapped to `Storage`.
pub fn map_axis_diesel_error(error: DieselError) -> AxisConfigRepositoryError {
    match error {
        DieselError::DatabaseError(DatabaseErrorKind::UniqueViolation, info) => {
            match info.constraint_name() {
                Some("uq_product_type_axis_config_versions_one_draft") => {
                    AxisConfigRepositoryError::DraftAlreadyExists
                }

                Some("product_type_axis_config_version_axes_pkey") => {
                    AxisConfigRepositoryError::DuplicateAxis
                }

                _ => {
                    tracing::error!("Unexpected unique constraint violation");

                    AxisConfigRepositoryError::Storage(
                        "Unexpected unique constraint violation".into(),
                    )
                }
            }
        }

        DieselError::DatabaseError(DatabaseErrorKind::ForeignKeyViolation | DatabaseErrorKind::RestrictViolation, info) => {
            match info.constraint_name() {
                Some("fk_product_type_axis_config_version_axes_link") => {
                    AxisConfigRepositoryError::AttributeNotLinked
                }

                Some("fk_product_type_axis_config_version_axes_version") => {
                    AxisConfigRepositoryError::VersionNotFound
                }

                Some("fk_product_type_axis_config_versions_product_type") => {
                    AxisConfigRepositoryError::NotFound
                }

                _ => {
                    tracing::error!(
                        constraint = ?info.constraint_name(),
                        "Foreign key constraint violation"
                    );

                    AxisConfigRepositoryError::Storage("Foreign key constraint violation".into())
                }
            }
        }

        DieselError::NotFound => AxisConfigRepositoryError::VersionNotFound,

        other => {
            tracing::error!("Database operation failed: {other}");

            AxisConfigRepositoryError::Storage(Box::new(other))
        }
    }
}

pub fn map_read_storage_error(
    error: impl std::error::Error + Send + Sync + 'static,
) -> ProductTypeReadRepositoryError {
    ProductTypeReadRepositoryError::Storage(Box::new(error))
}

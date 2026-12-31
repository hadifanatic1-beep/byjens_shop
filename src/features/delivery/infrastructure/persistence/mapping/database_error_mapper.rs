use diesel::result::{DatabaseErrorKind, Error as DieselError};

use crate::features::delivery::application::ports::{
    DeliveryAddressRepositoryError, DeliveryCatalogRepositoryError,
};

pub fn map_address_diesel_error(error: DieselError) -> DeliveryAddressRepositoryError {
    match error {
        DieselError::DatabaseError(DatabaseErrorKind::UniqueViolation, info)
            if info.constraint_name() == Some("uq_delivery_addresses_default_per_owner") =>
        {
            DeliveryAddressRepositoryError::DuplicateDefault
        }
        DieselError::NotFound => DeliveryAddressRepositoryError::NotFound,
        other => {
            tracing::error!("Delivery address database operation failed: {other}");
            DeliveryAddressRepositoryError::Storage(Box::new(other))
        }
    }
}

pub fn map_address_pool_error(
    error: diesel_async::pooled_connection::deadpool::PoolError,
) -> DeliveryAddressRepositoryError {
    tracing::error!("Failed to get database connection: {error}");
    DeliveryAddressRepositoryError::Storage(Box::new(error))
}

pub fn map_catalog_diesel_error(error: DieselError) -> DeliveryCatalogRepositoryError {
    match error {
        DieselError::DatabaseError(DatabaseErrorKind::UniqueViolation, info) => {
            match info.constraint_name() {
                Some("uq_delivery_methods_code") => {
                    DeliveryCatalogRepositoryError::DuplicateMethodCode
                }
                Some("uq_delivery_coverage_rules_match") => {
                    DeliveryCatalogRepositoryError::DuplicateCoverageRule
                }
                _ => {
                    tracing::error!("Unexpected delivery catalog unique constraint violation");
                    DeliveryCatalogRepositoryError::Storage(
                        "Unexpected delivery catalog unique constraint violation".into(),
                    )
                }
            }
        }
        DieselError::DatabaseError(DatabaseErrorKind::ForeignKeyViolation, info)
            if info.constraint_name() == Some("fk_delivery_coverage_rules_method") =>
        {
            DeliveryCatalogRepositoryError::MethodNotFound
        }
        DieselError::NotFound => DeliveryCatalogRepositoryError::MethodNotFound,
        other => {
            tracing::error!("Delivery catalog database operation failed: {other}");
            DeliveryCatalogRepositoryError::Storage(Box::new(other))
        }
    }
}

pub fn map_catalog_pool_error(
    error: diesel_async::pooled_connection::deadpool::PoolError,
) -> DeliveryCatalogRepositoryError {
    tracing::error!("Failed to get database connection: {error}");
    DeliveryCatalogRepositoryError::Storage(Box::new(error))
}

use diesel::result::{DatabaseErrorKind, Error as DieselError};

use crate::features::delivery::application::ports::DeliveryAddressRepositoryError;

pub fn map_diesel_error(error: DieselError) -> DeliveryAddressRepositoryError {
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

pub fn map_pool_error(
    error: diesel_async::pooled_connection::deadpool::PoolError,
) -> DeliveryAddressRepositoryError {
    tracing::error!("Failed to get database connection: {error}");
    DeliveryAddressRepositoryError::Storage(Box::new(error))
}

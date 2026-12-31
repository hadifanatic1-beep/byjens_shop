use async_trait::async_trait;
use thiserror::Error;
use uuid::Uuid;

use crate::features::delivery::domain::{DeliveryAddress, DeliveryAddressError};

#[derive(Debug, Error)]
pub enum DeliveryAddressRepositoryError {
    #[error("Delivery address was not found")]
    NotFound,
    #[error("Delivery address was modified concurrently")]
    Conflict,
    #[error("The owner already has a default delivery address")]
    DuplicateDefault,
    #[error(transparent)]
    Domain(#[from] DeliveryAddressError),
    #[error("Invalid delivery address data stored in database: {0}")]
    InvalidStoredData(String),
    #[error("Delivery address storage operation failed")]
    Storage(#[source] Box<dyn std::error::Error + Send + Sync>),
}

#[cfg_attr(test, mockall::automock)]
#[async_trait]
pub trait DeliveryAddressRepository: Send + Sync {
    async fn insert(&self, address: DeliveryAddress) -> Result<(), DeliveryAddressRepositoryError>;

    async fn list_by_owner(
        &self,
        owner_user_id: Uuid,
    ) -> Result<Vec<DeliveryAddress>, DeliveryAddressRepositoryError>;

    async fn find_by_id(
        &self,
        owner_user_id: Uuid,
        address_id: Uuid,
    ) -> Result<Option<DeliveryAddress>, DeliveryAddressRepositoryError>;

    async fn replace(
        &self,
        address: DeliveryAddress,
        expected_updated_at: chrono::DateTime<chrono::Utc>,
    ) -> Result<DeliveryAddress, DeliveryAddressRepositoryError>;

    async fn set_default(
        &self,
        owner_user_id: Uuid,
        address_id: Uuid,
        now: chrono::DateTime<chrono::Utc>,
    ) -> Result<(), DeliveryAddressRepositoryError>;

    async fn delete(
        &self,
        owner_user_id: Uuid,
        address_id: Uuid,
    ) -> Result<(), DeliveryAddressRepositoryError>;
}

use std::sync::Arc;

use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::features::delivery::{
    application::ports::{DeliveryAddressRepository, DeliveryAddressRepositoryError},
    domain::{DeliveryAddress, DeliveryAddressError},
};

#[derive(Debug, Clone)]
pub struct CreateDeliveryAddressCommand {
    pub owner_user_id: Uuid,
    pub label: Option<String>,
    pub recipient_name: String,
    pub recipient_phone: String,
    pub country_code: String,
    pub region: Option<String>,
    pub city: String,
    pub postal_code: Option<String>,
    pub address_line_1: String,
    pub address_line_2: Option<String>,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub is_default: bool,
    pub now: DateTime<Utc>,
}

#[derive(Debug, thiserror::Error)]
pub enum CreateDeliveryAddressError {
    #[error(transparent)]
    Domain(#[from] DeliveryAddressError),
    #[error("The owner already has a default delivery address")]
    DuplicateDefault,
    #[error("Unexpected error while creating delivery address")]
    Unexpected(#[source] DeliveryAddressRepositoryError),
}

pub struct CreateDeliveryAddress {
    repository: Arc<dyn DeliveryAddressRepository>,
}

impl CreateDeliveryAddress {
    pub fn new(repository: Arc<dyn DeliveryAddressRepository>) -> Self {
        Self { repository }
    }

    pub async fn execute(
        &self,
        command: CreateDeliveryAddressCommand,
    ) -> Result<DeliveryAddress, CreateDeliveryAddressError> {
        let address = DeliveryAddress::new(
            command.owner_user_id,
            command.label,
            command.recipient_name,
            command.recipient_phone,
            command.country_code,
            command.region,
            command.city,
            command.postal_code,
            command.address_line_1,
            command.address_line_2,
            command.latitude,
            command.longitude,
            command.is_default,
            command.now,
        )?;

        self.repository
            .insert(address.clone())
            .await
            .map_err(|error| match error {
                DeliveryAddressRepositoryError::Domain(error) => {
                    CreateDeliveryAddressError::Domain(error)
                }
                DeliveryAddressRepositoryError::DuplicateDefault => {
                    CreateDeliveryAddressError::DuplicateDefault
                }
                other => CreateDeliveryAddressError::Unexpected(other),
            })?;

        Ok(address)
    }
}

#[derive(Debug, thiserror::Error)]
#[error("Unexpected error while listing delivery addresses")]
pub struct ListDeliveryAddressesError(#[source] pub DeliveryAddressRepositoryError);

pub struct ListDeliveryAddresses {
    repository: Arc<dyn DeliveryAddressRepository>,
}

impl ListDeliveryAddresses {
    pub fn new(repository: Arc<dyn DeliveryAddressRepository>) -> Self {
        Self { repository }
    }

    pub async fn execute(
        &self,
        owner_user_id: Uuid,
    ) -> Result<Vec<DeliveryAddress>, ListDeliveryAddressesError> {
        self.repository
            .list_by_owner(owner_user_id)
            .await
            .map_err(ListDeliveryAddressesError)
    }
}

#[derive(Debug, thiserror::Error)]
#[error("Unexpected error while loading delivery address")]
pub struct GetDeliveryAddressError(#[source] pub DeliveryAddressRepositoryError);

pub struct GetDeliveryAddress {
    repository: Arc<dyn DeliveryAddressRepository>,
}

impl GetDeliveryAddress {
    pub fn new(repository: Arc<dyn DeliveryAddressRepository>) -> Self {
        Self { repository }
    }

    pub async fn execute(
        &self,
        owner_user_id: Uuid,
        address_id: Uuid,
    ) -> Result<Option<DeliveryAddress>, GetDeliveryAddressError> {
        self.repository
            .find_by_id(owner_user_id, address_id)
            .await
            .map_err(GetDeliveryAddressError)
    }
}

#[derive(Debug, Clone)]
pub struct UpdateDeliveryAddressCommand {
    pub owner_user_id: Uuid,
    pub address_id: Uuid,
    pub label: Option<String>,
    pub recipient_name: String,
    pub recipient_phone: String,
    pub country_code: String,
    pub region: Option<String>,
    pub city: String,
    pub postal_code: Option<String>,
    pub address_line_1: String,
    pub address_line_2: Option<String>,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub now: DateTime<Utc>,
}

#[derive(Debug, thiserror::Error)]
pub enum UpdateDeliveryAddressError {
    #[error("Delivery address was not found")]
    NotFound,
    #[error(transparent)]
    Domain(#[from] DeliveryAddressError),
    #[error("Delivery address was modified concurrently")]
    Conflict,
    #[error("Unexpected error while updating delivery address")]
    Unexpected(#[source] DeliveryAddressRepositoryError),
}

pub struct UpdateDeliveryAddress {
    repository: Arc<dyn DeliveryAddressRepository>,
}

impl UpdateDeliveryAddress {
    pub fn new(repository: Arc<dyn DeliveryAddressRepository>) -> Self {
        Self { repository }
    }

    pub async fn execute(
        &self,
        command: UpdateDeliveryAddressCommand,
    ) -> Result<DeliveryAddress, UpdateDeliveryAddressError> {
        let existing = self
            .repository
            .find_by_id(command.owner_user_id, command.address_id)
            .await
            .map_err(UpdateDeliveryAddressError::Unexpected)?
            .ok_or(UpdateDeliveryAddressError::NotFound)?;

        let updated = existing.with_updated_details(
            command.label,
            command.recipient_name,
            command.recipient_phone,
            command.country_code,
            command.region,
            command.city,
            command.postal_code,
            command.address_line_1,
            command.address_line_2,
            command.latitude,
            command.longitude,
            command.now,
        )?;

        self.repository
            .replace(updated, existing.updated_at())
            .await
            .map_err(|error| match error {
                DeliveryAddressRepositoryError::NotFound => {
                    UpdateDeliveryAddressError::NotFound
                }
                DeliveryAddressRepositoryError::Conflict => {
                    UpdateDeliveryAddressError::Conflict
                }
                DeliveryAddressRepositoryError::Domain(error) => {
                    UpdateDeliveryAddressError::Domain(error)
                }
                other => UpdateDeliveryAddressError::Unexpected(other),
            })
    }
}

#[derive(Debug, thiserror::Error)]
pub enum SetDefaultDeliveryAddressError {
    #[error("Delivery address was not found")]
    NotFound,
    #[error("Unexpected error while setting default delivery address")]
    Unexpected(#[source] DeliveryAddressRepositoryError),
}

pub struct SetDefaultDeliveryAddress {
    repository: Arc<dyn DeliveryAddressRepository>,
}

impl SetDefaultDeliveryAddress {
    pub fn new(repository: Arc<dyn DeliveryAddressRepository>) -> Self {
        Self { repository }
    }

    pub async fn execute(
        &self,
        owner_user_id: Uuid,
        address_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<(), SetDefaultDeliveryAddressError> {
        self.repository
            .set_default(owner_user_id, address_id, now)
            .await
            .map_err(|error| match error {
                DeliveryAddressRepositoryError::NotFound => {
                    SetDefaultDeliveryAddressError::NotFound
                }
                other => SetDefaultDeliveryAddressError::Unexpected(other),
            })
    }
}

#[derive(Debug, thiserror::Error)]
pub enum DeleteDeliveryAddressError {
    #[error("Delivery address was not found")]
    NotFound,
    #[error("Unexpected error while deleting delivery address")]
    Unexpected(#[source] DeliveryAddressRepositoryError),
}

pub struct DeleteDeliveryAddress {
    repository: Arc<dyn DeliveryAddressRepository>,
}

impl DeleteDeliveryAddress {
    pub fn new(repository: Arc<dyn DeliveryAddressRepository>) -> Self {
        Self { repository }
    }

    pub async fn execute(
        &self,
        owner_user_id: Uuid,
        address_id: Uuid,
    ) -> Result<(), DeleteDeliveryAddressError> {
        self.repository
            .delete(owner_user_id, address_id)
            .await
            .map_err(|error| match error {
                DeliveryAddressRepositoryError::NotFound => {
                    DeleteDeliveryAddressError::NotFound
                }
                other => DeleteDeliveryAddressError::Unexpected(other),
            })
    }
}

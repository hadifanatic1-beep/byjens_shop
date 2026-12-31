mod address_repository;

pub use address_repository::{DeliveryAddressRepository, DeliveryAddressRepositoryError};

#[cfg(test)]
pub use address_repository::MockDeliveryAddressRepository;

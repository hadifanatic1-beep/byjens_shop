pub mod address;
pub mod error;

pub use address::DeliveryAddress;
pub use error::DeliveryAddressError;

#[cfg(test)]
mod tests;

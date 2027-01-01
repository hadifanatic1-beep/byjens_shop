//! Outbound OTP delivery contract. Concrete SMS providers live in adapters.

use async_trait::async_trait;
use thiserror::Error;

use crate::features::auth::domain::{OtpCode, OtpPurpose};

#[derive(Debug, Error)]
#[error("OTP delivery failed")]
pub struct OtpDeliveryError;

#[cfg_attr(test, mockall::automock)]
#[async_trait]
pub trait OtpDelivery: Send + Sync {
    /// Implementations must never log or persist the plaintext code.
    async fn send(
        &self,
        phone_number: &str,
        purpose: OtpPurpose,
        code: &OtpCode,
    ) -> Result<(), OtpDeliveryError>;
}

//! Development-only fake OTP provider. It never contacts an SMS gateway.

use async_trait::async_trait;

use crate::{
    features::auth::{
        application::ports::{OtpCodeGenerator, OtpDelivery, OtpDeliveryError},
        domain::{OtpCode, OtpPurpose},
    },
};

const DEVELOPMENT_OTP: &str = "000000";

/// Fake provider for local development and automated tests only.
///
/// Application bootstrap must construct this adapter only when
/// `APP_ENV=development` and `OTP_PROVIDER=fake`. The matching code
/// generator ensures the persisted challenge digest is also created for 000000.
pub struct FakeOtpProvider;

impl FakeOtpProvider {
    pub(crate) fn new() -> Self {
        Self
    }
}

impl OtpCodeGenerator for FakeOtpProvider {
    fn generate(&self) -> OtpCode {
        OtpCode::parse(DEVELOPMENT_OTP).expect("the development OTP is a valid six-digit code")
    }
}

#[async_trait]
impl OtpDelivery for FakeOtpProvider {
    async fn send(
        &self,
        _phone_number: &str,
        _purpose: OtpPurpose,
        code: &OtpCode,
    ) -> Result<(), OtpDeliveryError> {
        if code.expose() == DEVELOPMENT_OTP {
            tracing::debug!("Fake OTP delivery accepted; use the fixed development code");
            Ok(())
        } else {
            tracing::error!("Fake OTP provider received a non-development code");
            Err(OtpDeliveryError)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_generator_always_returns_six_zeroes() {
        let provider = FakeOtpProvider::new();
        assert_eq!(provider.generate().expose(), "000000");
    }

    #[tokio::test]
    async fn fake_delivery_accepts_only_the_fixed_code() {
        let provider = FakeOtpProvider::new();
        let fixed = OtpCode::parse("000000").expect("valid fixed code");
        let other = OtpCode::parse("123456").expect("valid test code");

        assert!(
            provider
                .send("+14155550123", OtpPurpose::CustomerLogin, &fixed)
                .await
                .is_ok()
        );
        assert!(
            provider
                .send("+14155550123", OtpPurpose::CustomerLogin, &other)
                .await
                .is_err()
        );
    }
}

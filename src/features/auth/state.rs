//! Runtime dependencies composed for the Auth feature.

use std::sync::Arc;

use crate::features::auth::application::ports::{OtpCodeGenerator, OtpDelivery};

#[derive(Clone, Default)]
pub struct AuthState {
    /// Absent when OTP delivery is deliberately disabled for this runtime.
    otp_delivery: Option<Arc<dyn OtpDelivery>>,
    /// Paired with the delivery adapter so the challenge digest matches the
    /// exact code delivered by that provider.
    otp_code_generator: Option<Arc<dyn OtpCodeGenerator>>,
}

impl AuthState {
    pub fn new(
        otp_delivery: Arc<dyn OtpDelivery>,
        otp_code_generator: Arc<dyn OtpCodeGenerator>,
    ) -> Self {
        Self {
            otp_delivery: Some(otp_delivery),
            otp_code_generator: Some(otp_code_generator),
        }
    }

    pub fn disabled() -> Self {
        Self::default()
    }

    pub fn otp_components(
        &self,
    ) -> Option<(Arc<dyn OtpDelivery>, Arc<dyn OtpCodeGenerator>)> {
        Some((
            Arc::clone(self.otp_delivery.as_ref()?),
            Arc::clone(self.otp_code_generator.as_ref()?),
        ))
    }

    pub fn otp_enabled(&self) -> bool {
        self.otp_components().is_some()
    }
}

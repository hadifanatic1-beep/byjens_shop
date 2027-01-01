//! Runtime dependencies composed for the Auth feature.

use std::sync::Arc;

use crate::features::auth::application::{\n    CompleteOtpLogin, RequestOtp,\n    ports::{OtpCodeGenerator, OtpDelivery, UserRepository},\n};

#[derive(Clone, Default)]
pub struct AuthState {
    /// Absent when OTP delivery is deliberately disabled for this runtime.
    otp_delivery: Option<Arc<dyn OtpDelivery>>,
    /// Paired with the delivery adapter so the challenge digest matches the
    /// exact code delivered by that provider.
    otp_code_generator: Option<Arc<dyn OtpCodeGenerator>>,
    /// Auth-owned identity persistence used by verified customer/staff login.
    user_repository: Option<Arc<dyn UserRepository>>,\n    request_otp: Option<Arc<RequestOtp>>,\n    complete_otp_login: Option<Arc<CompleteOtpLogin>>,
}

impl AuthState {
    pub fn new(
        otp_delivery: Arc<dyn OtpDelivery>,
        otp_code_generator: Arc<dyn OtpCodeGenerator>,
    ) -> Self {
        Self {
            otp_delivery: Some(otp_delivery),
            otp_code_generator: Some(otp_code_generator),
            user_repository: None,\n            request_otp: None,\n            complete_otp_login: None,
        }
    }

    pub fn disabled() -> Self {
        Self::default()
    }

    /// Attaches the Auth identity repository independently of OTP delivery
    /// mode, so production can keep OTP disabled without losing persistence DI.
    pub fn with_user_repository(mut self, repository: Arc<dyn UserRepository>) -> Self {
        self.user_repository = Some(repository);
        self
    }

    pub fn user_repository(&self) -> Option<Arc<dyn UserRepository>> {
        self.user_repository.as_ref().map(Arc::clone)
    }

    pub fn otp_components(&self) -> Option<(Arc<dyn OtpDelivery>, Arc<dyn OtpCodeGenerator>)> {
        Some((
            Arc::clone(self.otp_delivery.as_ref()?),
            Arc::clone(self.otp_code_generator.as_ref()?),
        ))
    }

    pub fn otp_enabled(&self) -> bool {
        self.otp_components().is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::auth::application::ports::MockUserRepository;

    #[test]
    fn disabled_otp_state_still_exposes_auth_user_repository() {
        let repository: Arc<dyn UserRepository> = Arc::new(MockUserRepository::new());
        let state = AuthState::disabled().with_user_repository(Arc::clone(&repository));

        assert!(state.user_repository().is_some());
        assert!(!state.otp_enabled());
    }
}

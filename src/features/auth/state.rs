//! Runtime dependencies composed for the Auth feature.

use std::sync::Arc;

use crate::features::auth::application::{
    CompleteOtpLogin, RequestOtp,
    ports::{OtpCodeGenerator, OtpDelivery, UserRepository},
};

#[derive(Clone, Default)]
pub struct AuthState {
    /// Absent when OTP delivery is deliberately disabled for this runtime.
    otp_delivery: Option<Arc<dyn OtpDelivery>>,
    /// Paired with the delivery adapter so the challenge digest matches the
    /// exact code delivered by that provider.
    otp_code_generator: Option<Arc<dyn OtpCodeGenerator>>,
    /// Auth-owned identity persistence used by verified customer/staff login.
    user_repository: Option<Arc<dyn UserRepository>>,
    request_otp: Option<Arc<RequestOtp>>,
    complete_otp_login: Option<Arc<CompleteOtpLogin>>,
}

impl AuthState {
    pub fn new(
        otp_delivery: Arc<dyn OtpDelivery>,
        otp_code_generator: Arc<dyn OtpCodeGenerator>,
    ) -> Self {
        Self {
            otp_delivery: Some(otp_delivery),
            otp_code_generator: Some(otp_code_generator),
            user_repository: None,
            request_otp: None,
            complete_otp_login: None,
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

    /// Attaches the application use cases exposed by the public OTP HTTP API.
    pub fn with_otp_use_cases(
        mut self,
        request_otp: Arc<RequestOtp>,
        complete_otp_login: Arc<CompleteOtpLogin>,
    ) -> Self {
        self.request_otp = Some(request_otp);
        self.complete_otp_login = Some(complete_otp_login);
        self
    }

    pub fn request_otp(&self) -> Option<Arc<RequestOtp>> {
        self.request_otp.as_ref().map(Arc::clone)
    }

    pub fn complete_otp_login(&self) -> Option<Arc<CompleteOtpLogin>> {
        self.complete_otp_login.as_ref().map(Arc::clone)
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

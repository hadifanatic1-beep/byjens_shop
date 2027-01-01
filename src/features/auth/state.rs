//! Runtime dependencies composed for the Auth feature.

use std::sync::Arc;

use crate::features::auth::application::{
    CompleteOtpLogin, ListActiveSessions, RevokeAllSessions, RevokeOtherSessions, RevokeSession, RequestOtp,
    ValidateSession,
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
    validate_session: Option<Arc<ValidateSession>>,
    list_active_sessions: Option<Arc<ListActiveSessions>>,
    revoke_session: Option<Arc<RevokeSession>>,
    revoke_all_sessions: Option<Arc<RevokeAllSessions>>,
    revoke_other_sessions: Option<Arc<RevokeOtherSessions>>,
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
            validate_session: None,
            list_active_sessions: None,
            revoke_session: None,
            revoke_all_sessions: None,
            revoke_other_sessions: None,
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

    /// Attaches server-side session validation and lifecycle use cases.
    /// This is independent of OTP delivery so existing sessions remain
    /// verifiable even when a new OTP provider is disabled.
    pub fn with_session_use_cases(
        mut self,
        validate_session: Arc<ValidateSession>,
        list_active_sessions: Arc<ListActiveSessions>,
        revoke_session: Arc<RevokeSession>,
        revoke_all_sessions: Arc<RevokeAllSessions>,
        revoke_other_sessions: Arc<RevokeOtherSessions>,
    ) -> Self {
        self.validate_session = Some(validate_session);
        self.list_active_sessions = Some(list_active_sessions);
        self.revoke_session = Some(revoke_session);
        self.revoke_all_sessions = Some(revoke_all_sessions);
        self.revoke_other_sessions = Some(revoke_other_sessions);
        self
    }

    pub fn validate_session(&self) -> Option<Arc<ValidateSession>> {
        self.validate_session.as_ref().map(Arc::clone)
    }

    pub fn list_active_sessions(&self) -> Option<Arc<ListActiveSessions>> {
        self.list_active_sessions.as_ref().map(Arc::clone)
    }

    pub fn revoke_session(&self) -> Option<Arc<RevokeSession>> {
        self.revoke_session.as_ref().map(Arc::clone)
    }

    pub fn revoke_all_sessions(&self) -> Option<Arc<RevokeAllSessions>> {
        self.revoke_all_sessions.as_ref().map(Arc::clone)
    }

    pub fn revoke_other_sessions(&self) -> Option<Arc<RevokeOtherSessions>> {
        self.revoke_other_sessions.as_ref().map(Arc::clone)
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

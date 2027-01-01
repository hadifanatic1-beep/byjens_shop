use std::sync::Arc;

use chrono::{DateTime, Utc};
use thiserror::Error;

use crate::features::auth::{
    application::{
        CreateSession, CreateSessionInput, IssuedSession, OtpUseCaseError,
        OtpVerificationResult, SessionMetadata, SessionUseCaseError, UserRepository,
        UserRepositoryError, VerifyOtp, VerifyOtpInput,
    },
    domain::{OtpPurpose, SessionAudience},
};

#[derive(Debug, Clone)]
pub struct CompleteOtpLoginInput {
    pub phone_number: String,
    pub purpose: OtpPurpose,
    pub code: String,
    pub metadata: SessionMetadata,
}

#[derive(Debug, Error)]
pub enum CompleteOtpLoginError {
    #[error("The one-time code is invalid or the account is not eligible to sign in")]
    InvalidCredentials,
    #[error(transparent)]
    Otp(#[from] OtpUseCaseError),
    #[error(transparent)]
    UserRepository(#[from] UserRepositoryError),
    #[error(transparent)]
    Session(#[from] SessionUseCaseError),
}

/// Completes the OTP login boundary: consume the challenge, resolve or create
/// the audience-eligible user, then issue a server-side session.
pub struct CompleteOtpLogin {
    verify_otp: Arc<VerifyOtp>,
    users: Arc<dyn UserRepository>,
    create_session: Arc<CreateSession>,
}

impl CompleteOtpLogin {
    pub fn new(
        verify_otp: Arc<VerifyOtp>,
        users: Arc<dyn UserRepository>,
        create_session: Arc<CreateSession>,
    ) -> Self {
        Self {
            verify_otp,
            users,
            create_session,
        }
    }

    pub async fn execute(
        &self,
        input: CompleteOtpLoginInput,
        now: DateTime<Utc>,
    ) -> Result<IssuedSession, CompleteOtpLoginError> {
        let verification = self
            .verify_otp
            .execute(
                VerifyOtpInput {
                    phone_number: input.phone_number.clone(),
                    purpose: input.purpose,
                    code: input.code,
                },
                now,
            )
            .await?;

        if verification != OtpVerificationResult::Verified {
            return Err(CompleteOtpLoginError::InvalidCredentials);
        }

        let (user, audience) = match input.purpose {
            OtpPurpose::CustomerLogin => (
                self.users
                    .find_or_create_customer(&input.phone_number, now)
                    .await?,
                SessionAudience::Customer,
            ),
            OtpPurpose::AdminLogin => (
                self.users
                    .find_active_staff_by_phone(&input.phone_number, now)
                    .await?,
                SessionAudience::Admin,
            ),
        };

        let Some(user) = user else {
            return Err(CompleteOtpLoginError::InvalidCredentials);
        };

        self.create_session
            .execute(
                CreateSessionInput {
                    user_id: user.id,
                    audience,
                    metadata: input.metadata,
                },
                now,
            )
            .await
            .map_err(Into::into)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Duration;
    use uuid::Uuid;

    use crate::features::auth::application::ports::{
        MockOtpChallengeRepository, MockSessionRepository, MockUserRepository,
    };

    fn verified_otp() -> Arc<VerifyOtp> {
        let mut repository = MockOtpChallengeRepository::new();
        repository
            .expect_verify_and_consume()
            .returning(|_, _, _, _, _, _| Ok(OtpVerificationResult::Verified));
        Arc::new(VerifyOtp::new(Arc::new(repository), [7_u8; 32], 5).unwrap())
    }

    fn session_creator(
        expected_user_id: Uuid,
        expected_audience: SessionAudience,
    ) -> Arc<CreateSession> {
        let mut repository = MockSessionRepository::new();
        repository
            .expect_create()
            .withf(move |session| {
                session.user_id == expected_user_id && session.audience == expected_audience
            })
            .returning(|_| Ok(()));
        Arc::new(
            CreateSession::new(
                Arc::new(repository),
                Duration::minutes(30),
                Duration::days(30),
            )
            .unwrap(),
        )
    }

    fn unused_session_creator() -> Arc<CreateSession> {
        let mut repository = MockSessionRepository::new();
        repository.expect_create().times(0).returning(|_| Ok(()));
        Arc::new(
            CreateSession::new(
                Arc::new(repository),
                Duration::minutes(30),
                Duration::days(30),
            )
            .unwrap(),
        )
    }

    fn user() -> crate::features::auth::application::AuthUser {
        crate::features::auth::application::AuthUser {
            id: Uuid::new_v4(),
            phone_number: "+14155550123".to_owned(),
            phone_verified_at: Some(Utc::now()),
            first_name: None,
            last_name: None,
            email: None,
        }
    }

    #[tokio::test]
    async fn customer_login_creates_or_resolves_customer_and_issues_customer_session() {
        let expected_user = user();
        let expected_id = expected_user.id;
        let mut users = MockUserRepository::new();
        users
            .expect_find_or_create_customer()
            .returning(move |_, _| Ok(Some(expected_user.clone())));

        let login = CompleteOtpLogin::new(
            verified_otp(),
            Arc::new(users),
            session_creator(expected_id, SessionAudience::Customer),
        );

        let issued = login
            .execute(
                CompleteOtpLoginInput {
                    phone_number: "+14155550123".to_owned(),
                    purpose: OtpPurpose::CustomerLogin,
                    code: "000000".to_owned(),
                    metadata: SessionMetadata::default(),
                },
                Utc::now(),
            )
            .await
            .expect("verified customer can sign in");

        assert_ne!(issued.session_id, Uuid::nil());
        assert_eq!(issued.token.expose().len(), 64);
    }

    #[tokio::test]
    async fn admin_login_requires_a_pre_provisioned_staff_user() {
        let mut users = MockUserRepository::new();
        users
            .expect_find_active_staff_by_phone()
            .returning(|_, _| Ok(None));

        let login = CompleteOtpLogin::new(
            verified_otp(),
            Arc::new(users),
            unused_session_creator(),
        );

        let error = login
            .execute(
                CompleteOtpLoginInput {
                    phone_number: "+14155550123".to_owned(),
                    purpose: OtpPurpose::AdminLogin,
                    code: "000000".to_owned(),
                    metadata: SessionMetadata::default(),
                },
                Utc::now(),
            )
            .await
            .expect_err("admin users must be provisioned");

        assert!(matches!(error, CompleteOtpLoginError::InvalidCredentials));
    }
}

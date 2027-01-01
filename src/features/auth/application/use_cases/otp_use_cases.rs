use std::sync::Arc;

use chrono::{DateTime, Duration, Utc};
use thiserror::Error;
use uuid::Uuid;

use crate::features::auth::{
    application::ports::{
        NewOtpChallenge, OtpChallengeRepository, OtpChallengeRepositoryError, OtpCodeGenerator,
        OtpDelivery, OtpDeliveryError, OtpVerificationResult,
    },
    domain::{OtpCode, OtpPurpose},
};

#[derive(Debug, Clone, Copy)]
pub struct OtpPolicy {
    pub code_ttl: Duration,
    pub resend_cooldown: Duration,
    pub max_attempts: i16,
}

#[derive(Debug, Clone)]
pub struct RequestOtpInput {
    pub phone_number: String,
    pub purpose: OtpPurpose,
}

#[derive(Debug, Clone)]
pub struct VerifyOtpInput {
    pub phone_number: String,
    pub purpose: OtpPurpose,
    pub code: String,
}

#[derive(Debug, Error)]
pub enum OtpUseCaseError {
    #[error("Invalid OTP input or policy: {0}")]
    InvalidInput(String),
    #[error(transparent)]
    Repository(#[from] OtpChallengeRepositoryError),
    #[error(transparent)]
    Delivery(#[from] OtpDeliveryError),
}

fn validate_phone_number(phone_number: &str) -> bool {
    let Some(digits) = phone_number.strip_prefix('+') else {
        return false;
    };
    (8..=15).contains(&digits.len())
        && digits.as_bytes()[0].is_ascii_digit()
        && digits.as_bytes()[0] != b'0'
        && digits.bytes().all(|byte| byte.is_ascii_digit())
}

fn validate_policy(policy: OtpPolicy) -> Result<(), OtpUseCaseError> {
    if policy.code_ttl <= Duration::zero()
        || policy.code_ttl > Duration::minutes(15)
        || policy.resend_cooldown <= Duration::zero()
        || policy.resend_cooldown > Duration::minutes(10)
        || !(1..=10).contains(&policy.max_attempts)
    {
        return Err(OtpUseCaseError::InvalidInput(
            "OTP TTL, resend cooldown, or maximum attempts is outside the allowed range".to_owned(),
        ));
    }
    Ok(())
}

/// Requests an OTP without disclosing whether a phone is registered or
/// eligible for the selected audience. Customer login also supports signup.
pub struct RequestOtp {
    repository: Arc<dyn OtpChallengeRepository>,
    delivery: Arc<dyn OtpDelivery>,
    code_generator: Arc<dyn OtpCodeGenerator>,
    hmac_key: [u8; 32],
    policy: OtpPolicy,
}

impl RequestOtp {
    pub fn new(
        repository: Arc<dyn OtpChallengeRepository>,
        delivery: Arc<dyn OtpDelivery>,
        code_generator: Arc<dyn OtpCodeGenerator>,
        hmac_key: [u8; 32],
        policy: OtpPolicy,
    ) -> Result<Self, OtpUseCaseError> {
        validate_policy(policy)?;
        Ok(Self {
            repository,
            delivery,
            code_generator,
            hmac_key,
            policy,
        })
    }

    pub async fn execute(
        &self,
        input: RequestOtpInput,
        now: DateTime<Utc>,
    ) -> Result<(), OtpUseCaseError> {
        if !validate_phone_number(&input.phone_number) {
            return Err(OtpUseCaseError::InvalidInput(
                "Phone number must use E.164 format".to_owned(),
            ));
        }

        if !self
            .repository
            .is_eligible(&input.phone_number, input.purpose)
            .await?
        {
            // Deliberately indistinguishable from cooldown/no-op to callers.
            return Ok(());
        }

        let expires_at = now
            .checked_add_signed(self.policy.code_ttl)
            .ok_or_else(|| {
                OtpUseCaseError::InvalidInput("OTP expiry is out of range".to_owned())
            })?;
        let resend_after = now
            .checked_add_signed(self.policy.resend_cooldown)
            .ok_or_else(|| {
                OtpUseCaseError::InvalidInput("OTP cooldown is out of range".to_owned())
            })?;
        let id = Uuid::new_v4();
        let code = self.code_generator.generate();
        let code_hash = code.digest(&self.hmac_key, id, &input.phone_number, input.purpose);

        let created = self
            .repository
            .create(NewOtpChallenge {
                id,
                phone_number: input.phone_number.clone(),
                purpose: input.purpose,
                code_hash,
                created_at: now,
                expires_at,
                resend_after,
            })
            .await?;

        if !created {
            return Ok(());
        }

        if let Err(error) = self
            .delivery
            .send(&input.phone_number, input.purpose, &code)
            .await
        {
            self.repository.consume(id, now).await?;
            return Err(OtpUseCaseError::Delivery(error));
        }

        Ok(())
    }
}

/// Consumes an OTP exactly once. The HTTP layer should map every non-Verified
/// result to the same public authentication error.
pub struct VerifyOtp {
    repository: Arc<dyn OtpChallengeRepository>,
    hmac_key: [u8; 32],
    max_attempts: i16,
}

impl VerifyOtp {
    pub fn new(
        repository: Arc<dyn OtpChallengeRepository>,
        hmac_key: [u8; 32],
        max_attempts: i16,
    ) -> Result<Self, OtpUseCaseError> {
        if !(1..=10).contains(&max_attempts) {
            return Err(OtpUseCaseError::InvalidInput(
                "Maximum OTP attempts must be between 1 and 10".to_owned(),
            ));
        }
        Ok(Self {
            repository,
            hmac_key,
            max_attempts,
        })
    }

    pub async fn execute(
        &self,
        input: VerifyOtpInput,
        now: DateTime<Utc>,
    ) -> Result<OtpVerificationResult, OtpUseCaseError> {
        if !validate_phone_number(&input.phone_number) {
            return Ok(OtpVerificationResult::Invalid);
        }
        let Some(code) = OtpCode::parse(&input.code) else {
            return Ok(OtpVerificationResult::Invalid);
        };

        self.repository
            .verify_and_consume(
                &input.phone_number,
                input.purpose,
                &code,
                &self.hmac_key,
                now,
                self.max_attempts,
            )
            .await
            .map_err(Into::into)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phone_validation_requires_e164() {
        assert!(validate_phone_number("+989121234567"));
        assert!(!validate_phone_number("989121234567"));
        assert!(!validate_phone_number("+012345678"));
        assert!(!validate_phone_number("+123"));
        assert!(!validate_phone_number("+1234567890123456"));
        assert!(!validate_phone_number("+12abc67890"));
    }

    #[tokio::test]
    async fn request_otp_persists_the_digest_for_the_generated_fake_code() {
        use crate::features::auth::{
            application::ports::{MockOtpChallengeRepository, MockOtpDelivery},
            infrastructure::FakeOtpProvider,
        };

        let key = [42_u8; 32];
        let expected_key = key;
        let mut repository = MockOtpChallengeRepository::new();
        repository
            .expect_is_eligible()
            .returning(|_, _| Ok(true));
        repository
            .expect_create()
            .returning(move |challenge| {
                let code = OtpCode::parse("000000").expect("fixed fake code is valid");
                let expected = code.digest(
                    &expected_key,
                    challenge.id,
                    &challenge.phone_number,
                    challenge.purpose,
                );
                assert_eq!(challenge.code_hash, expected);
                Ok(true)
            });

        let mut delivery = MockOtpDelivery::new();
        delivery
            .expect_send()
            .withf(|_, _, code| code.expose() == "000000")
            .returning(|_, _, _| Ok(()));

        let provider = Arc::new(FakeOtpProvider::new());
        let requester = RequestOtp::new(
            Arc::new(repository),
            Arc::new(delivery),
            provider,
            key,
            OtpPolicy {
                code_ttl: Duration::minutes(5),
                resend_cooldown: Duration::seconds(30),
                max_attempts: 5,
            },
        )
        .expect("valid OTP policy");

        requester
            .execute(
                RequestOtpInput {
                    phone_number: "+14155550123".to_owned(),
                    purpose: OtpPurpose::CustomerLogin,
                },
                Utc::now(),
            )
            .await
            .expect("fake OTP request succeeds");
    }

    #[test]
    fn otp_policy_rejects_unsafe_limits() {
        assert!(
            validate_policy(OtpPolicy {
                code_ttl: Duration::minutes(5),
                resend_cooldown: Duration::seconds(30),
                max_attempts: 5,
            })
            .is_ok()
        );
        assert!(
            validate_policy(OtpPolicy {
                code_ttl: Duration::minutes(16),
                resend_cooldown: Duration::seconds(30),
                max_attempts: 5,
            })
            .is_err()
        );
        assert!(
            validate_policy(OtpPolicy {
                code_ttl: Duration::minutes(5),
                resend_cooldown: Duration::seconds(30),
                max_attempts: 11,
            })
            .is_err()
        );
    }
}

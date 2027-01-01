mod otp_challenge_repository;
mod otp_code_generator;
mod otp_delivery;
mod session_repository;
mod user_repository;

pub use otp_challenge_repository::{
    NewOtpChallenge, OtpChallengeRepository, OtpChallengeRepositoryError, OtpVerificationResult,
};
pub use otp_code_generator::OtpCodeGenerator;
pub use otp_delivery::{OtpDelivery, OtpDeliveryError};
pub use session_repository::{
    ActiveSession, ActiveSessionSummary, NewSession, SessionRepository, SessionRepositoryError,
};
pub use user_repository::{AuthUser, UserRepository, UserRepositoryError};

#[cfg(test)]
pub use otp_challenge_repository::MockOtpChallengeRepository;
#[cfg(test)]
pub use otp_delivery::MockOtpDelivery;
#[cfg(test)]
pub use session_repository::MockSessionRepository;
#[cfg(test)]
pub use user_repository::MockUserRepository;

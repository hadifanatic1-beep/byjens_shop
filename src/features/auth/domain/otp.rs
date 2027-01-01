//! OTP primitives. Codes are short-lived credentials and are never persisted in plaintext.

use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;
use uuid::Uuid;

type HmacSha256 = Hmac<Sha256>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OtpPurpose {
    CustomerLogin,
    AdminLogin,
}

impl OtpPurpose {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::CustomerLogin => "customer_login",
            Self::AdminLogin => "admin_login",
        }
    }
}

/// A six-digit one-time code. Debug intentionally redacts the credential.
#[derive(Clone, PartialEq, Eq)]
pub struct OtpCode(String);

impl std::fmt::Debug for OtpCode {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("OtpCode([REDACTED])")
    }
}

impl OtpCode {
    /// Generate an unbiased six-digit code using UUID v4's OS-backed CSPRNG.
    pub fn generate() -> Self {
        const RANGE: u64 = 1_000_000;
        const ACCEPT_BELOW: u32 = (u32::MAX / RANGE as u32) * RANGE as u32;
        loop {
            let random = Uuid::new_v4();
            let bytes: [u8; 4] = random.as_bytes()[..4]
                .try_into()
                .expect("the first four UUID bytes always exist");
            let value = u32::from_be_bytes(bytes);
            if value < ACCEPT_BELOW {
                return Self(format!("{:06}", value % RANGE as u32));
            }
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        if value.len() == 6 && value.bytes().all(|byte| byte.is_ascii_digit()) {
            Some(Self(value.to_owned()))
        } else {
            None
        }
    }

    pub fn expose(&self) -> &str {
        &self.0
    }

    /// Bind the digest to the challenge, phone, and purpose. A server-side
    /// 256-bit key prevents offline enumeration of the six-digit code space.
    pub fn digest(
        &self,
        key: &[u8; 32],
        challenge_id: Uuid,
        phone_number: &str,
        purpose: OtpPurpose,
    ) -> [u8; 32] {
        let mut mac = HmacSha256::new_from_slice(key).expect("HMAC accepts keys of every length");
        mac.update(b"byjens-shop:auth:otp:v1:");
        mac.update(challenge_id.as_bytes());
        mac.update(phone_number.as_bytes());
        mac.update(b":");
        mac.update(purpose.as_str().as_bytes());
        mac.update(b":");
        mac.update(self.0.as_bytes());
        let bytes = mac.finalize().into_bytes();
        let mut digest = [0_u8; 32];
        digest.copy_from_slice(&bytes);
        digest
    }

    /// Constant-time comparison for fixed-length digests.
    pub fn digest_matches(
        &self,
        key: &[u8; 32],
        challenge_id: Uuid,
        phone_number: &str,
        purpose: OtpPurpose,
        expected: &[u8],
    ) -> bool {
        if expected.len() != 32 {
            return false;
        }

        let mut mac = HmacSha256::new_from_slice(key).expect("HMAC accepts keys of every length");
        mac.update(b"byjens-shop:auth:otp:v1:");
        mac.update(challenge_id.as_bytes());
        mac.update(phone_number.as_bytes());
        mac.update(b":");
        mac.update(purpose.as_str().as_bytes());
        mac.update(b":");
        mac.update(self.0.as_bytes());
        mac.verify_slice(expected).is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_codes_are_six_digits_and_parseable() {
        let code = OtpCode::generate();
        assert_eq!(code.expose().len(), 6);
        assert!(code.expose().bytes().all(|byte| byte.is_ascii_digit()));
        assert_eq!(OtpCode::parse(code.expose()), Some(code));
    }

    #[test]
    fn parsing_rejects_non_six_digit_codes() {
        assert!(OtpCode::parse("12345").is_none());
        assert!(OtpCode::parse("1234567").is_none());
        assert!(OtpCode::parse("12a456").is_none());
    }

    #[test]
    fn digest_is_bound_to_challenge_phone_and_purpose() {
        let key = [7_u8; 32];
        let id = Uuid::new_v4();
        let code = OtpCode::parse("012345").expect("valid code");
        let digest = code.digest(&key, id, "+989121234567", OtpPurpose::CustomerLogin);
        assert!(code.digest_matches(
            &key,
            id,
            "+989121234567",
            OtpPurpose::CustomerLogin,
            &digest
        ));
        assert!(!code.digest_matches(
            &key,
            Uuid::new_v4(),
            "+989121234567",
            OtpPurpose::CustomerLogin,
            &digest
        ));
        assert!(!code.digest_matches(&key, id, "+989121234567", OtpPurpose::AdminLogin, &digest));
        assert!(!code.digest_matches(
            &key,
            id,
            "+989121234568",
            OtpPurpose::CustomerLogin,
            &digest
        ));
    }

    #[test]
    fn debug_output_never_contains_the_code() {
        let code = OtpCode::parse("012345").expect("valid code");
        assert!(!format!("{code:?}").contains("012345"));
    }
}

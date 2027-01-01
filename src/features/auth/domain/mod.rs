//! Framework-independent authentication and authorization primitives.

mod otp;
pub use otp::{OtpCode, OtpPurpose};

use std::collections::HashSet;

use chrono::{DateTime, Utc};
use sha2::{Digest, Sha256};
use uuid::Uuid;

pub const CUSTOMER_SESSION_COOKIE: &str = "__Host-customer_session";
pub const ADMIN_SESSION_COOKIE: &str = "__Host-admin_session";
pub const SESSION_TOKEN_BYTES: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionAudience {
    Customer,
    Admin,
}

impl SessionAudience {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Customer => "customer",
            Self::Admin => "admin",
        }
    }

    pub const fn cookie_name(self) -> &'static str {
        match self {
            Self::Customer => CUSTOMER_SESSION_COOKIE,
            Self::Admin => ADMIN_SESSION_COOKIE,
        }
    }
}

/// Raw credential: deliver it in a secure cookie and persist only its hash.
#[derive(Clone, PartialEq, Eq)]
pub struct SessionToken(String);

impl std::fmt::Debug for SessionToken {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("SessionToken([REDACTED])")
    }
}

impl SessionToken {
    /// Two UUID v4 values provide 244 bits of entropy after version/variant
    /// bits are reserved, exceeding the 128-bit minimum for bearer secrets.
    pub fn generate() -> Self {
        let mut bytes = [0_u8; SESSION_TOKEN_BYTES];
        bytes[..16].copy_from_slice(Uuid::new_v4().as_bytes());
        bytes[16..].copy_from_slice(Uuid::new_v4().as_bytes());
        Self(hex_encode(&bytes))
    }

    /// Accept only the exact lowercase hexadecimal format we issue.
    pub fn parse(value: &str) -> Option<Self> {
        if value.len() != SESSION_TOKEN_BYTES * 2
            || !value
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        {
            return None;
        }
        Some(Self(value.to_owned()))
    }

    pub fn expose(&self) -> &str {
        &self.0
    }

    /// SHA-256 is suitable for high-entropy random tokens, unlike passwords.
    /// The raw bearer token is never written to persistent storage.
    pub fn token_hash(&self) -> [u8; 32] {
        let digest = Sha256::digest(self.0.as_bytes());
        let mut hash = [0_u8; 32];
        hash.copy_from_slice(&digest);
        hash
    }
}

fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut encoded = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        encoded.push(HEX[(byte >> 4) as usize] as char);
        encoded.push(HEX[(byte & 0x0f) as usize] as char);
    }
    encoded
}

/// Identity established by a validated, non-revoked server-side session.
#[derive(Debug, Clone)]
pub struct AuthenticatedPrincipal {
    pub user_id: Uuid,
    pub session_id: Uuid,
    pub audience: SessionAudience,
    permissions: HashSet<String>,
}

impl AuthenticatedPrincipal {
    pub fn new(
        user_id: Uuid,
        session_id: Uuid,
        audience: SessionAudience,
        permissions: impl IntoIterator<Item = String>,
    ) -> Self {
        Self {
            user_id,
            session_id,
            audience,
            permissions: permissions.into_iter().collect(),
        }
    }

    pub fn has_permission(&self, permission: &str) -> bool {
        self.permissions.contains(permission)
    }

    pub fn permissions(&self) -> impl Iterator<Item = &str> {
        self.permissions.iter().map(String::as_str)
    }

    pub fn is_admin(&self) -> bool {
        self.audience == SessionAudience::Admin
    }
}

#[derive(Debug, Clone)]
pub struct SessionValidity {
    pub idle_expires_at: DateTime<Utc>,
    pub absolute_expires_at: DateTime<Utc>,
    pub revoked_at: Option<DateTime<Utc>>,
}

impl SessionValidity {
    pub fn is_valid_at(&self, now: DateTime<Utc>) -> bool {
        self.revoked_at.is_none() && now < self.idle_expires_at && now < self.absolute_expires_at
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn principal_checks_permissions_exactly() {
        let principal = AuthenticatedPrincipal::new(
            Uuid::new_v4(),
            Uuid::new_v4(),
            SessionAudience::Admin,
            ["catalog.manage".to_owned(), "orders.read".to_owned()],
        );
        assert!(principal.has_permission("catalog.manage"));
        assert!(principal.has_permission("orders.read"));
        assert!(!principal.has_permission("orders.manage"));
        assert!(!principal.has_permission("catalog"));
    }

    #[test]
    fn customer_principal_is_not_admin() {
        let principal = AuthenticatedPrincipal::new(
            Uuid::new_v4(),
            Uuid::new_v4(),
            SessionAudience::Customer,
            ["catalog.read".to_owned()],
        );
        assert!(!principal.is_admin());
        assert_eq!(principal.audience.as_str(), "customer");
    }

    #[test]
    fn generated_session_tokens_are_unique_fixed_length_and_parseable() {
        let first = SessionToken::generate();
        let second = SessionToken::generate();
        assert_eq!(first.expose().len(), 64);
        assert_ne!(first, second);
        assert_eq!(SessionToken::parse(first.expose()), Some(first));
    }

    #[test]
    fn malformed_session_tokens_are_rejected() {
        assert!(SessionToken::parse("too-short").is_none());
        assert!(SessionToken::parse(&"A".repeat(64)).is_none());
        assert!(SessionToken::parse(&"g".repeat(64)).is_none());
    }

    #[test]
    fn raw_token_is_not_the_persisted_hash() {
        let token = SessionToken::generate();
        assert_ne!(token.expose().as_bytes(), token.token_hash().as_slice());
        assert_eq!(token.token_hash().len(), 32);
    }

    #[test]
    fn debug_output_never_contains_the_raw_session_token() {
        let token = SessionToken::generate();
        assert!(!format!("{token:?}").contains(token.expose()));
    }

    #[test]
    fn session_validity_checks_revocation_and_both_expiries() {
        let now = Utc::now();
        let valid = SessionValidity {
            idle_expires_at: now + chrono::Duration::minutes(5),
            absolute_expires_at: now + chrono::Duration::hours(1),
            revoked_at: None,
        };
        assert!(valid.is_valid_at(now));
        let expired = SessionValidity {
            idle_expires_at: now,
            ..valid.clone()
        };
        assert!(!expired.is_valid_at(now));
        let revoked = SessionValidity {
            revoked_at: Some(now),
            ..valid
        };
        assert!(!revoked.is_valid_at(now));
    }

    #[test]
    fn cookie_names_are_host_scoped_and_audience_specific() {
        assert_eq!(
            SessionAudience::Customer.cookie_name(),
            "__Host-customer_session"
        );
        assert_eq!(SessionAudience::Admin.cookie_name(), "__Host-admin_session");
    }
}

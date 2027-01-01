use std::net::SocketAddr;

use anyhow::{Context, Result};

use crate::shared::database::{
    DEFAULT_IDLE_IN_TRANSACTION_TIMEOUT_SECS, DEFAULT_LOCK_TIMEOUT_SECS,
    DEFAULT_POOL_CREATE_TIMEOUT_SECS, DEFAULT_POOL_MAX_SIZE, DEFAULT_POOL_RECYCLE_TIMEOUT_SECS,
    DEFAULT_POOL_WAIT_TIMEOUT_SECS, DEFAULT_STATEMENT_TIMEOUT_SECS,
};

/// Runtime environment, selected with `APP_ENV`. Unset means
/// production: authentication fails closed unless the operator has
/// explicitly opted into the local-development bypass below.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppEnvironment {
    Development,
    Production,
}

impl AppEnvironment {
    fn parse(value: Option<String>) -> Result<Self> {
        match value.as_deref().map(str::trim) {
            None | Some("") | Some("production") => Ok(Self::Production),
            Some("development") => Ok(Self::Development),
            Some(other) => {
                anyhow::bail!("APP_ENV must be 'development' or 'production', got '{other}'")
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OtpProviderMode {
    Fake,
    Disabled,
}

impl OtpProviderMode {
    fn parse(value: Option<String>, environment: AppEnvironment) -> Result<Self> {
        match value.as_deref().map(str::trim) {
            None | Some("") => Ok(match environment {
                AppEnvironment::Development => Self::Fake,
                AppEnvironment::Production => Self::Disabled,
            }),
            Some("fake") if environment == AppEnvironment::Development => Ok(Self::Fake),
            Some("fake") => anyhow::bail!("OTP_PROVIDER=fake is forbidden in production"),
            Some("disabled") => Ok(Self::Disabled),
            Some(other) => {
                anyhow::bail!("OTP_PROVIDER must be 'fake' or 'disabled', got '{other}'")
            }
        }
    }
}

pub struct Config {
    pub database_url: String,
    pub otp_provider: OtpProviderMode,
    /// 256-bit HMAC key used to hash short-lived OTP challenges.
    /// Required whenever OTP delivery is enabled.
    pub otp_hmac_key: Option<[u8; 32]>,
    pub server_address: SocketAddr,
    pub environment: AppEnvironment,
    /// Bearer token required for mutating requests. `None` is only
    /// reachable in explicit local-development unauthenticated mode
    /// (`APP_ENV=development` together with
    /// `ALLOW_UNAUTHENTICATED_WRITES=true`); production startup fails
    /// without a key. See `validate_admin_api_key`.
    pub admin_api_key: Option<String>,
    /// Explicit local-development opt-in that permits starting
    /// without an admin API key. Never honored in production.
    pub allow_unauthenticated_writes: bool,
    pub db_pool_max_size: usize,
    /// PostgreSQL `statement_timeout` for pooled connections, in
    /// seconds (`DB_STATEMENT_TIMEOUT_SECS`); `0` disables it.
    pub db_statement_timeout_secs: u64,
    /// PostgreSQL `lock_timeout` for pooled connections, in
    /// seconds (`DB_LOCK_TIMEOUT_SECS`); `0` disables it.
    pub db_lock_timeout_secs: u64,
    /// PostgreSQL `idle_in_transaction_session_timeout` for
    /// pooled connections, in seconds
    /// (`DB_IDLE_IN_TRANSACTION_TIMEOUT_SECS`); `0` disables it.
    pub db_idle_in_transaction_timeout_secs: u64,
    /// Deadpool checkout wait timeout, in seconds
    /// (`DB_POOL_WAIT_TIMEOUT_SECS`); `0` waits without a bound.
    pub db_pool_wait_timeout_secs: u64,
    /// Deadpool connection-create timeout, in seconds
    /// (`DB_POOL_CREATE_TIMEOUT_SECS`); `0` waits without a bound.
    pub db_pool_create_timeout_secs: u64,
    /// Deadpool recycle timeout, in seconds
    /// (`DB_POOL_RECYCLE_TIMEOUT_SECS`); `0` waits without a bound.
    pub db_pool_recycle_timeout_secs: u64,
    pub request_timeout_secs: u64,
    pub cors_allowed_origins: Vec<String>,
}

impl Config {
    pub fn load() -> Result<Self> {
        let database_url = std::env::var("DATABASE_URL")
            .context("DATABASE_URL environment variable is not set")?;

        let server_address = std::env::var("SERVER_ADDRESS")
            .ok()
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| "127.0.0.1:3000".to_string())
            .parse()
            .context("SERVER_ADDRESS must be a valid socket address")?;

        let environment = AppEnvironment::parse(std::env::var("APP_ENV").ok())?;

        let otp_provider = OtpProviderMode::parse(std::env::var("OTP_PROVIDER").ok(), environment)?;
        let otp_hmac_key = parse_otp_hmac_key(
            std::env::var("OTP_HMAC_KEY").ok(),
            otp_provider == OtpProviderMode::Fake,
        )?;

        let allow_unauthenticated_writes = parse_bool_env("ALLOW_UNAUTHENTICATED_WRITES")?;

        let admin_api_key = validate_admin_api_key(
            environment,
            allow_unauthenticated_writes,
            std::env::var("ADMIN_API_KEY").ok(),
        )?;

        let db_pool_max_size = parse_env_or("DB_POOL_MAX_SIZE", DEFAULT_POOL_MAX_SIZE)?;
        let db_statement_timeout_secs =
            parse_env_or("DB_STATEMENT_TIMEOUT_SECS", DEFAULT_STATEMENT_TIMEOUT_SECS)?;
        let db_lock_timeout_secs = parse_env_or("DB_LOCK_TIMEOUT_SECS", DEFAULT_LOCK_TIMEOUT_SECS)?;
        let db_idle_in_transaction_timeout_secs = parse_env_or(
            "DB_IDLE_IN_TRANSACTION_TIMEOUT_SECS",
            DEFAULT_IDLE_IN_TRANSACTION_TIMEOUT_SECS,
        )?;
        let db_pool_wait_timeout_secs =
            parse_env_or("DB_POOL_WAIT_TIMEOUT_SECS", DEFAULT_POOL_WAIT_TIMEOUT_SECS)?;
        let db_pool_create_timeout_secs = parse_env_or(
            "DB_POOL_CREATE_TIMEOUT_SECS",
            DEFAULT_POOL_CREATE_TIMEOUT_SECS,
        )?;
        let db_pool_recycle_timeout_secs = parse_env_or(
            "DB_POOL_RECYCLE_TIMEOUT_SECS",
            DEFAULT_POOL_RECYCLE_TIMEOUT_SECS,
        )?;
        let request_timeout_secs = parse_env_or("REQUEST_TIMEOUT_SECS", 30u64)?;

        let cors_allowed_origins = std::env::var("CORS_ALLOWED_ORIGINS")
            .unwrap_or_default()
            .split(',')
            .map(str::trim)
            .filter(|origin| !origin.is_empty())
            .map(ToOwned::to_owned)
            .collect();

        Ok(Self {
            database_url,
            otp_provider,
            otp_hmac_key,
            server_address,
            environment,
            admin_api_key,
            allow_unauthenticated_writes,
            db_pool_max_size,
            db_statement_timeout_secs,
            db_lock_timeout_secs,
            db_idle_in_transaction_timeout_secs,
            db_pool_wait_timeout_secs,
            db_pool_create_timeout_secs,
            db_pool_recycle_timeout_secs,
            request_timeout_secs,
            cors_allowed_origins,
        })
    }
}


/// Parses a 256-bit OTP HMAC key from exactly 64 hexadecimal characters.
/// The key is mandatory when an OTP provider is active and is never echoed
/// in configuration errors.
fn parse_otp_hmac_key(value: Option<String>, required: bool) -> Result<Option<[u8; 32]>> {
    let Some(value) = value.filter(|value| !value.trim().is_empty()) else {
        if required {
            anyhow::bail!("OTP_HMAC_KEY is required when OTP delivery is enabled");
        }
        return Ok(None);
    };

    let value = value.trim();
    if value.len() != 64 || !value.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        anyhow::bail!("OTP_HMAC_KEY must be exactly 64 hexadecimal characters (32 bytes)");
    }

    let mut key = [0_u8; 32];
    for (index, chunk) in value.as_bytes().as_chunks::<2>().0.iter().enumerate() {
        let pair = std::str::from_utf8(chunk).expect("hexadecimal ASCII is valid UTF-8");
        key[index] =
            u8::from_str_radix(pair, 16).expect("validated hexadecimal byte pair must parse");
    }

    Ok(Some(key))
}

/// Fail-closed admin-key validation. A missing or whitespace-only
/// key is an error in production, and in development unless the
/// operator explicitly opted into unauthenticated local writes with
/// `ALLOW_UNAUTHENTICATED_WRITES=true`. The key itself is never
/// included in error messages.
pub(crate) fn validate_admin_api_key(
    environment: AppEnvironment,
    allow_unauthenticated_writes: bool,
    admin_api_key: Option<String>,
) -> Result<Option<String>> {
    let trimmed = admin_api_key
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty());

    match trimmed {
        Some(key) => Ok(Some(key)),
        None => match environment {
            AppEnvironment::Production => {
                anyhow::bail!(
                    "ADMIN_API_KEY is required in production: refusing to start with \
                     unauthenticated write endpoints"
                );
            }
            AppEnvironment::Development if allow_unauthenticated_writes => Ok(None),
            AppEnvironment::Development => {
                anyhow::bail!(
                    "ADMIN_API_KEY is not set: refusing to start. Set ADMIN_API_KEY, or \
                     explicitly opt into unauthenticated local development with \
                     APP_ENV=development and ALLOW_UNAUTHENTICATED_WRITES=true"
                );
            }
        },
    }
}

fn parse_bool_env(name: &str) -> Result<bool> {
    match std::env::var(name) {
        Err(_) => Ok(false),
        Ok(value) => match value.trim().to_ascii_lowercase().as_str() {
            "" | "false" | "0" | "no" => Ok(false),
            "true" | "1" | "yes" => Ok(true),
            _ => anyhow::bail!("{name} must be a boolean (true/false)"),
        },
    }
}

fn parse_env_or<T>(name: &str, default: T) -> Result<T>
where
    T: std::str::FromStr,
    T::Err: std::error::Error + Send + Sync + 'static,
{
    match std::env::var(name) {
        Ok(value) if !value.trim().is_empty() => value
            .trim()
            .parse::<T>()
            .with_context(|| format!("{name} must be a valid number")),
        _ => Ok(default),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn production_requires_admin_api_key() {
        assert!(validate_admin_api_key(AppEnvironment::Production, false, None).is_err());
        assert!(
            validate_admin_api_key(AppEnvironment::Production, false, Some(String::new())).is_err()
        );
        assert!(
            validate_admin_api_key(AppEnvironment::Production, false, Some("   ".to_owned()))
                .is_err()
        );
    }

    #[test]
    fn production_never_honors_unauthenticated_bypass() {
        assert!(validate_admin_api_key(AppEnvironment::Production, true, None).is_err());
    }

    #[test]
    fn production_accepts_configured_admin_api_key() {
        let key = validate_admin_api_key(
            AppEnvironment::Production,
            false,
            Some("  secret-key  ".to_owned()),
        )
        .expect("configured key must be accepted");
        assert_eq!(key.as_deref(), Some("secret-key"));
    }

    #[test]
    fn development_without_explicit_bypass_requires_admin_api_key() {
        assert!(validate_admin_api_key(AppEnvironment::Development, false, None).is_err());
    }

    #[test]
    fn development_with_explicit_bypass_allows_missing_key() {
        let key = validate_admin_api_key(AppEnvironment::Development, true, None)
            .expect("explicit local bypass must be accepted");
        assert_eq!(key, None);
    }

    #[test]
    fn development_accepts_configured_admin_api_key() {
        let key = validate_admin_api_key(AppEnvironment::Development, false, Some("k".to_owned()))
            .expect("configured key must be accepted");
        assert_eq!(key.as_deref(), Some("k"));
    }

    #[test]
    fn otp_hmac_key_requires_exactly_32_bytes_when_otp_is_enabled() {
        assert!(parse_otp_hmac_key(None, true).is_err());
        assert!(parse_otp_hmac_key(Some("00".repeat(31)), true).is_err());
        assert!(parse_otp_hmac_key(Some("zz".repeat(32)), true).is_err());

        let key = parse_otp_hmac_key(Some("ab".repeat(32)), true)
            .expect("valid key")
            .expect("key required");
        assert_eq!(key, [0xab; 32]);
        assert_eq!(parse_otp_hmac_key(None, false).unwrap(), None);
        assert!(parse_otp_hmac_key(Some("bad".to_owned()), false).is_err());
    }

    #[test]
    fn fake_otp_provider_is_development_only() {
        assert_eq!(
            OtpProviderMode::parse(None, AppEnvironment::Development).unwrap(),
            OtpProviderMode::Fake
        );
        assert_eq!(
            OtpProviderMode::parse(None, AppEnvironment::Production).unwrap(),
            OtpProviderMode::Disabled
        );
        assert!(
            OtpProviderMode::parse(Some("fake".to_owned()), AppEnvironment::Production).is_err()
        );
        assert_eq!(
            OtpProviderMode::parse(Some("disabled".to_owned()), AppEnvironment::Production)
                .unwrap(),
            OtpProviderMode::Disabled
        );
    }

    #[test]
    fn app_environment_defaults_to_production_and_rejects_unknown_values() {
        assert_eq!(
            AppEnvironment::parse(None).expect("unset APP_ENV parses"),
            AppEnvironment::Production
        );
        assert_eq!(
            AppEnvironment::parse(Some("development".to_owned())).expect("development parses"),
            AppEnvironment::Development
        );
        assert!(AppEnvironment::parse(Some("staging".to_owned())).is_err());
    }
}

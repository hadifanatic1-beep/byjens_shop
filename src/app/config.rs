use std::net::SocketAddr;

use anyhow::{Context, Result};

use crate::shared::database::DEFAULT_POOL_MAX_SIZE;

pub struct Config {
    pub database_url: String,
    pub server_address: SocketAddr,
    /// Bearer token required for mutating requests. `None` means write
    /// endpoints are open — the server warns about this at startup and it
    /// is only acceptable for local development.
    pub admin_api_key: Option<String>,
    pub db_pool_max_size: usize,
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

        let admin_api_key = std::env::var("ADMIN_API_KEY")
            .ok()
            .filter(|value| !value.trim().is_empty());

        let db_pool_max_size = parse_env_or("DB_POOL_MAX_SIZE", DEFAULT_POOL_MAX_SIZE)?;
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
            server_address,
            admin_api_key,
            db_pool_max_size,
            request_timeout_secs,
            cors_allowed_origins,
        })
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

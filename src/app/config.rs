use std::net::SocketAddr;

use anyhow::{Context, Result};

pub struct Config {
    pub database_url: String,
    pub server_address: SocketAddr,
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

        Ok(Self {
            database_url,
            server_address,
        })
    }
}

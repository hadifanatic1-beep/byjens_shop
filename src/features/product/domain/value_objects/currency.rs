use std::fmt;

use thiserror::Error;

use crate::features::product::constraints::PRODUCT_CURRENCY_LENGTH;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Currency(String);

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum CurrencyError {
    #[error("currency must be a three-letter code")]
    InvalidCurrency,
}

impl Currency {
    /// Normalizes a currency code: trimmed and uppercased. The
    /// result must be a three-letter alphabetic code. There is no
    /// default — a missing or invalid currency is an error.
    pub fn new(value: impl Into<String>) -> Result<Self, CurrencyError> {
        let value = value.into().trim().to_ascii_uppercase();

        if value.len() != PRODUCT_CURRENCY_LENGTH
            || !value.bytes().all(|byte| byte.is_ascii_alphabetic())
        {
            return Err(CurrencyError::InvalidCurrency);
        }

        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn into_inner(self) -> String {
        self.0
    }
}

impl fmt::Display for Currency {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

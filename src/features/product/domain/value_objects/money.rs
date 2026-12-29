use thiserror::Error;

use super::currency::{Currency, CurrencyError};

/// A monetary amount in a currency's smallest unit (e.g. cents,
/// or rial for IRR) together with its explicit currency. The
/// amount must not be negative.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Money {
    amount_minor: i64,
    currency: Currency,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum MoneyError {
    #[error("price cannot be negative")]
    InvalidPrice,

    #[error(transparent)]
    Currency(#[from] CurrencyError),
}

impl Money {
    pub fn new(amount_minor: i64, currency: impl Into<String>) -> Result<Self, MoneyError> {
        if amount_minor < 0 {
            return Err(MoneyError::InvalidPrice);
        }

        Ok(Self {
            amount_minor,
            currency: Currency::new(currency)?,
        })
    }

    pub fn amount_minor(&self) -> i64 {
        self.amount_minor
    }

    pub fn currency(&self) -> &Currency {
        &self.currency
    }
}

use std::fmt::{Display, Formatter, Result};

use super::error::OrderDomainError;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CurrencyCode(String);

impl CurrencyCode {
    pub fn new(value: impl Into<String>) -> std::result::Result<Self, OrderDomainError> {
        let value = value.into().trim().to_ascii_uppercase();
        if value.len() != 3 || !value.bytes().all(|byte| byte.is_ascii_alphabetic()) {
            return Err(OrderDomainError::InvalidCurrency);
        }

        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Display for CurrencyCode {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Money {
    amount_minor: i64,
    currency: CurrencyCode,
}

impl Money {
    pub fn new(
        amount_minor: i64,
        currency: CurrencyCode,
    ) -> std::result::Result<Self, OrderDomainError> {
        if amount_minor < 0 {
            return Err(OrderDomainError::InvalidUnitPrice);
        }

        Ok(Self {
            amount_minor,
            currency,
        })
    }

    pub fn amount_minor(&self) -> i64 {
        self.amount_minor
    }

    pub fn currency(&self) -> &CurrencyCode {
        &self.currency
    }

    pub fn checked_add(&self, other: &Self) -> std::result::Result<Self, OrderDomainError> {
        if self.currency != other.currency {
            return Err(OrderDomainError::CurrencyMismatch);
        }

        let amount_minor = self
            .amount_minor
            .checked_add(other.amount_minor)
            .ok_or(OrderDomainError::MoneyOverflow)?;

        Ok(Self {
            amount_minor,
            currency: self.currency.clone(),
        })
    }

    pub fn checked_mul(&self, quantity: i64) -> std::result::Result<Self, OrderDomainError> {
        if quantity <= 0 {
            return Err(OrderDomainError::InvalidQuantity);
        }

        let amount_minor = self
            .amount_minor
            .checked_mul(quantity)
            .ok_or(OrderDomainError::MoneyOverflow)?;

        Ok(Self {
            amount_minor,
            currency: self.currency.clone(),
        })
    }
}

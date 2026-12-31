use chrono::{DateTime, Utc};
use uuid::Uuid;

#[derive(Debug, thiserror::Error, Clone, PartialEq, Eq)]
pub enum DeliveryMethodError {
    #[error("delivery method code is invalid")]
    InvalidCode,
    #[error("delivery method title is invalid")]
    InvalidTitle,
    #[error("delivery method fee cannot be negative")]
    InvalidFee,
    #[error("delivery method currency must be a three-letter code")]
    InvalidCurrency,
    #[error("delivery method delivery-day range is invalid")]
    InvalidEta,
    #[error("delivery method timestamps are inconsistent")]
    InvalidTimestamps,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeliveryMethod {
    id: Uuid,
    code: String,
    title: String,
    fee_minor: i64,
    currency: String,
    min_delivery_days: i32,
    max_delivery_days: i32,
    is_active: bool,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl DeliveryMethod {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        code: impl Into<String>,
        title: impl Into<String>,
        fee_minor: i64,
        currency: impl Into<String>,
        min_delivery_days: i32,
        max_delivery_days: i32,
        is_active: bool,
        now: DateTime<Utc>,
    ) -> Result<Self, DeliveryMethodError> {
        let code = code.into().trim().to_ascii_lowercase();
        let title = title.into().trim().to_owned();
        let currency = currency.into().trim().to_ascii_uppercase();

        if code.is_empty()
            || code.len() > 32
            || !code
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
            || code.starts_with('-')
            || code.ends_with('-')
            || code.contains("--")
        {
            return Err(DeliveryMethodError::InvalidCode);
        }
        if title.is_empty() || title.chars().count() > 120 {
            return Err(DeliveryMethodError::InvalidTitle);
        }
        if fee_minor < 0 {
            return Err(DeliveryMethodError::InvalidFee);
        }
        if currency.len() != 3 || !currency.bytes().all(|byte| byte.is_ascii_uppercase()) {
            return Err(DeliveryMethodError::InvalidCurrency);
        }
        if min_delivery_days < 0 || max_delivery_days < min_delivery_days {
            return Err(DeliveryMethodError::InvalidEta);
        }

        Ok(Self {
            id: Uuid::new_v4(),
            code,
            title,
            fee_minor,
            currency,
            min_delivery_days,
            max_delivery_days,
            is_active,
            created_at: now,
            updated_at: now,
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub fn reconstitute(
        id: Uuid,
        code: String,
        title: String,
        fee_minor: i64,
        currency: String,
        min_delivery_days: i32,
        max_delivery_days: i32,
        is_active: bool,
        created_at: DateTime<Utc>,
        updated_at: DateTime<Utc>,
    ) -> Result<Self, DeliveryMethodError> {
        if created_at > updated_at {
            return Err(DeliveryMethodError::InvalidTimestamps);
        }

        let mut method = Self::new(
            code,
            title,
            fee_minor,
            currency,
            min_delivery_days,
            max_delivery_days,
            is_active,
            created_at,
        )?;
        if method.updated_at > updated_at {
            return Err(DeliveryMethodError::InvalidTimestamps);
        }
        method.id = id;
        method.updated_at = updated_at;
        Ok(method)
    }

    pub fn id(&self) -> Uuid {
        self.id
    }
    pub fn code(&self) -> &str {
        &self.code
    }
    pub fn title(&self) -> &str {
        &self.title
    }
    pub fn fee_minor(&self) -> i64 {
        self.fee_minor
    }
    pub fn currency(&self) -> &str {
        &self.currency
    }
    pub fn min_delivery_days(&self) -> i32 {
        self.min_delivery_days
    }
    pub fn max_delivery_days(&self) -> i32 {
        self.max_delivery_days
    }
    pub fn is_active(&self) -> bool {
        self.is_active
    }
    pub fn created_at(&self) -> DateTime<Utc> {
        self.created_at
    }
    pub fn updated_at(&self) -> DateTime<Utc> {
        self.updated_at
    }
}

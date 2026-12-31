use chrono::{DateTime, Utc};
use uuid::Uuid;

use super::DeliveryAddress;

#[derive(Debug, thiserror::Error, Clone, PartialEq, Eq)]
pub enum DeliveryCoverageRuleError {
    #[error("delivery coverage country code is invalid")]
    InvalidCountryCode,
    #[error("delivery coverage region is invalid")]
    InvalidRegion,
    #[error("delivery coverage city is invalid")]
    InvalidCity,
    #[error("delivery coverage postal code prefix is invalid")]
    InvalidPostalCodePrefix,
    #[error("delivery coverage priority cannot be negative")]
    InvalidPriority,
    #[error("delivery coverage rule timestamps are inconsistent")]
    InvalidTimestamps,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeliveryCoverageRule {
    id: Uuid,
    delivery_method_id: Uuid,
    country_code: String,
    region: Option<String>,
    city: Option<String>,
    postal_code_prefix: Option<String>,
    priority: i32,
    is_active: bool,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl DeliveryCoverageRule {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        delivery_method_id: Uuid,
        country_code: impl Into<String>,
        region: Option<String>,
        city: Option<String>,
        postal_code_prefix: Option<String>,
        priority: i32,
        is_active: bool,
        now: DateTime<Utc>,
    ) -> Result<Self, DeliveryCoverageRuleError> {
        let country_code = country_code.into().trim().to_ascii_uppercase();
        let region = normalize_optional(region);
        let city = normalize_optional(city);
        let postal_code_prefix = normalize_optional(postal_code_prefix);

        if country_code.len() != 2 || !country_code.bytes().all(|byte| byte.is_ascii_uppercase()) {
            return Err(DeliveryCoverageRuleError::InvalidCountryCode);
        }
        if region
            .as_ref()
            .is_some_and(|value| value.chars().count() > 160)
        {
            return Err(DeliveryCoverageRuleError::InvalidRegion);
        }
        if city
            .as_ref()
            .is_some_and(|value| value.chars().count() > 160)
        {
            return Err(DeliveryCoverageRuleError::InvalidCity);
        }
        if postal_code_prefix
            .as_ref()
            .is_some_and(|value| value.chars().count() > 32)
        {
            return Err(DeliveryCoverageRuleError::InvalidPostalCodePrefix);
        }
        if priority < 0 {
            return Err(DeliveryCoverageRuleError::InvalidPriority);
        }

        Ok(Self {
            id: Uuid::new_v4(),
            delivery_method_id,
            country_code,
            region,
            city,
            postal_code_prefix,
            priority,
            is_active,
            created_at: now,
            updated_at: now,
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub fn reconstitute(
        id: Uuid,
        delivery_method_id: Uuid,
        country_code: String,
        region: Option<String>,
        city: Option<String>,
        postal_code_prefix: Option<String>,
        priority: i32,
        is_active: bool,
        created_at: DateTime<Utc>,
        updated_at: DateTime<Utc>,
    ) -> Result<Self, DeliveryCoverageRuleError> {
        if created_at > updated_at {
            return Err(DeliveryCoverageRuleError::InvalidTimestamps);
        }
        let mut rule = Self::new(
            delivery_method_id,
            country_code,
            region,
            city,
            postal_code_prefix,
            priority,
            is_active,
            created_at,
        )?;
        rule.id = id;
        rule.updated_at = updated_at;
        Ok(rule)
    }

    pub fn matches(&self, address: &DeliveryAddress) -> bool {
        self.is_active
            && self.country_code == address.country_code()
            && self.region.as_ref().is_none_or(|region| {
                address
                    .region()
                    .is_some_and(|value| value.eq_ignore_ascii_case(region))
            })
            && self
                .city
                .as_ref()
                .is_none_or(|city| address.city().eq_ignore_ascii_case(city))
            && self.postal_code_prefix.as_ref().is_none_or(|prefix| {
                address
                    .postal_code()
                    .is_some_and(|value| value.starts_with(prefix))
            })
    }

    /// More constrained rules win. Priority breaks ties between equally specific rules.
    pub fn specificity(&self) -> (u8, usize, i32) {
        let constrained_fields = u8::from(self.region.is_some())
            + u8::from(self.city.is_some())
            + u8::from(self.postal_code_prefix.is_some());
        (
            constrained_fields,
            self.postal_code_prefix.as_ref().map_or(0, String::len),
            self.priority,
        )
    }

    pub fn id(&self) -> Uuid {
        self.id
    }

    pub fn delivery_method_id(&self) -> Uuid {
        self.delivery_method_id
    }

    pub fn country_code(&self) -> &str {
        &self.country_code
    }

    pub fn region(&self) -> Option<&str> {
        self.region.as_deref()
    }

    pub fn city(&self) -> Option<&str> {
        self.city.as_deref()
    }

    pub fn postal_code_prefix(&self) -> Option<&str> {
        self.postal_code_prefix.as_deref()
    }

    pub fn priority(&self) -> i32 {
        self.priority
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

fn normalize_optional(value: Option<String>) -> Option<String> {
    value
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}

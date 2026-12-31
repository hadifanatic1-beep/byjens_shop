use chrono::{DateTime, Utc};
use uuid::Uuid;

use super::error::DeliveryAddressError;

const LABEL_MAX: usize = 80;
const NAME_MAX: usize = 160;
const PHONE_MAX: usize = 32;
const LOCATION_MAX: usize = 160;
const POSTAL_CODE_MAX: usize = 32;
const ADDRESS_LINE_MAX: usize = 240;
const COORDINATE_SCALE: f64 = 10_000_000.0;

/// A saved destination owned by a customer account.
///
/// `owner_user_id` is an opaque identity issued by Auth. Delivery deliberately
/// does not own or import the Auth user aggregate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeliveryAddress {
    id: Uuid,
    owner_user_id: Uuid,
    label: Option<String>,
    recipient_name: String,
    recipient_phone: String,
    country_code: String,
    region: Option<String>,
    city: String,
    postal_code: Option<String>,
    address_line_1: String,
    address_line_2: Option<String>,
    latitude_e7: Option<i32>,
    longitude_e7: Option<i32>,
    is_default: bool,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl DeliveryAddress {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        owner_user_id: Uuid,
        label: Option<String>,
        recipient_name: impl Into<String>,
        recipient_phone: impl Into<String>,
        country_code: impl Into<String>,
        region: Option<String>,
        city: impl Into<String>,
        postal_code: Option<String>,
        address_line_1: impl Into<String>,
        address_line_2: Option<String>,
        latitude: Option<f64>,
        longitude: Option<f64>,
        is_default: bool,
        now: DateTime<Utc>,
    ) -> Result<Self, DeliveryAddressError> {
        let (
            label,
            recipient_name,
            recipient_phone,
            country_code,
            region,
            city,
            postal_code,
            address_line_1,
            address_line_2,
            latitude_e7,
            longitude_e7,
        ) = Self::normalize(
            label,
            recipient_name.into(),
            recipient_phone.into(),
            country_code.into(),
            region,
            city.into(),
            postal_code,
            address_line_1.into(),
            address_line_2,
            latitude,
            longitude,
        )?;

        Ok(Self {
            id: Uuid::new_v4(),
            owner_user_id,
            label,
            recipient_name,
            recipient_phone,
            country_code,
            region,
            city,
            postal_code,
            address_line_1,
            address_line_2,
            latitude_e7,
            longitude_e7,
            is_default,
            created_at: now,
            updated_at: now,
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub fn reconstitute(
        id: Uuid,
        owner_user_id: Uuid,
        label: Option<String>,
        recipient_name: String,
        recipient_phone: String,
        country_code: String,
        region: Option<String>,
        city: String,
        postal_code: Option<String>,
        address_line_1: String,
        address_line_2: Option<String>,
        latitude_e7: Option<i32>,
        longitude_e7: Option<i32>,
        is_default: bool,
        created_at: DateTime<Utc>,
        updated_at: DateTime<Utc>,
    ) -> Result<Self, DeliveryAddressError> {
        if created_at > updated_at {
            return Err(DeliveryAddressError::InvalidTimestamps);
        }

        let latitude = latitude_e7.map(|value| f64::from(value) / COORDINATE_SCALE);
        let longitude = longitude_e7.map(|value| f64::from(value) / COORDINATE_SCALE);
        let (
            label,
            recipient_name,
            recipient_phone,
            country_code,
            region,
            city,
            postal_code,
            address_line_1,
            address_line_2,
            normalized_latitude_e7,
            normalized_longitude_e7,
        ) = Self::normalize(
            label,
            recipient_name,
            recipient_phone,
            country_code,
            region,
            city,
            postal_code,
            address_line_1,
            address_line_2,
            latitude,
            longitude,
        )?;

        if normalized_latitude_e7 != latitude_e7 || normalized_longitude_e7 != longitude_e7 {
            return Err(DeliveryAddressError::InvalidCoordinates);
        }

        Ok(Self {
            id,
            owner_user_id,
            label,
            recipient_name,
            recipient_phone,
            country_code,
            region,
            city,
            postal_code,
            address_line_1,
            address_line_2,
            latitude_e7,
            longitude_e7,
            is_default,
            created_at,
            updated_at,
        })
    }

    #[allow(clippy::too_many_arguments, clippy::type_complexity)]
    fn normalize(
        label: Option<String>,
        recipient_name: String,
        recipient_phone: String,
        country_code: String,
        region: Option<String>,
        city: String,
        postal_code: Option<String>,
        address_line_1: String,
        address_line_2: Option<String>,
        latitude: Option<f64>,
        longitude: Option<f64>,
    ) -> Result<
        (
            Option<String>,
            String,
            String,
            String,
            Option<String>,
            String,
            Option<String>,
            String,
            Option<String>,
            Option<i32>,
            Option<i32>,
        ),
        DeliveryAddressError,
    > {
        let label = normalize_optional(label);
        let recipient_name = recipient_name.trim().to_owned();
        let recipient_phone = recipient_phone.trim().to_owned();
        let country_code = country_code.trim().to_ascii_uppercase();
        let region = normalize_optional(region);
        let city = city.trim().to_owned();
        let postal_code = normalize_optional(postal_code);
        let address_line_1 = address_line_1.trim().to_owned();
        let address_line_2 = normalize_optional(address_line_2);

        if label
            .as_ref()
            .is_some_and(|value| value.chars().count() > LABEL_MAX)
        {
            return Err(DeliveryAddressError::InvalidLabel);
        }
        if recipient_name.is_empty() || recipient_name.chars().count() > NAME_MAX {
            return Err(DeliveryAddressError::InvalidRecipientName);
        }
        if recipient_phone.is_empty() || recipient_phone.chars().count() > PHONE_MAX {
            return Err(DeliveryAddressError::InvalidRecipientPhone);
        }
        if country_code.len() != 2 || !country_code.bytes().all(|byte| byte.is_ascii_uppercase()) {
            return Err(DeliveryAddressError::InvalidCountryCode);
        }
        if region
            .as_ref()
            .is_some_and(|value| value.chars().count() > LOCATION_MAX)
        {
            return Err(DeliveryAddressError::InvalidRegion);
        }
        if city.is_empty() || city.chars().count() > LOCATION_MAX {
            return Err(DeliveryAddressError::InvalidCity);
        }
        if postal_code
            .as_ref()
            .is_some_and(|value| value.chars().count() > POSTAL_CODE_MAX)
        {
            return Err(DeliveryAddressError::InvalidPostalCode);
        }
        if address_line_1.is_empty()
            || address_line_1.chars().count() > ADDRESS_LINE_MAX
            || address_line_2
                .as_ref()
                .is_some_and(|value| value.chars().count() > ADDRESS_LINE_MAX)
        {
            return Err(DeliveryAddressError::InvalidAddressLine);
        }

        let (latitude_e7, longitude_e7) = match (latitude, longitude) {
            (Some(lat), Some(lon))
                if lat.is_finite()
                    && (-90.0..=90.0).contains(&lat)
                    && lon.is_finite()
                    && (-180.0..=180.0).contains(&lon) =>
            {
                (
                    Some((lat * COORDINATE_SCALE).round() as i32),
                    Some((lon * COORDINATE_SCALE).round() as i32),
                )
            }
            (None, None) => (None, None),
            _ => return Err(DeliveryAddressError::InvalidCoordinates),
        };

        Ok((
            label,
            recipient_name,
            recipient_phone,
            country_code,
            region,
            city,
            postal_code,
            address_line_1,
            address_line_2,
            latitude_e7,
            longitude_e7,
        ))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn with_updated_details(
        &self,
        label: Option<String>,
        recipient_name: String,
        recipient_phone: String,
        country_code: String,
        region: Option<String>,
        city: String,
        postal_code: Option<String>,
        address_line_1: String,
        address_line_2: Option<String>,
        latitude: Option<f64>,
        longitude: Option<f64>,
        now: DateTime<Utc>,
    ) -> Result<Self, DeliveryAddressError> {
        let (
            label,
            recipient_name,
            recipient_phone,
            country_code,
            region,
            city,
            postal_code,
            address_line_1,
            address_line_2,
            latitude_e7,
            longitude_e7,
        ) = Self::normalize(
            label,
            recipient_name,
            recipient_phone,
            country_code,
            region,
            city,
            postal_code,
            address_line_1,
            address_line_2,
            latitude,
            longitude,
        )?;

        Ok(Self {
            id: self.id,
            owner_user_id: self.owner_user_id,
            label,
            recipient_name,
            recipient_phone,
            country_code,
            region,
            city,
            postal_code,
            address_line_1,
            address_line_2,
            latitude_e7,
            longitude_e7,
            is_default: self.is_default,
            created_at: self.created_at,
            updated_at: std::cmp::max(now, self.updated_at + chrono::Duration::microseconds(1)),
        })
    }

    pub fn id(&self) -> Uuid {
        self.id
    }

    pub fn owner_user_id(&self) -> Uuid {
        self.owner_user_id
    }

    pub fn label(&self) -> Option<&str> {
        self.label.as_deref()
    }

    pub fn recipient_name(&self) -> &str {
        &self.recipient_name
    }

    pub fn recipient_phone(&self) -> &str {
        &self.recipient_phone
    }

    pub fn country_code(&self) -> &str {
        &self.country_code
    }

    pub fn region(&self) -> Option<&str> {
        self.region.as_deref()
    }

    pub fn city(&self) -> &str {
        &self.city
    }

    pub fn postal_code(&self) -> Option<&str> {
        self.postal_code.as_deref()
    }

    pub fn address_line_1(&self) -> &str {
        &self.address_line_1
    }

    pub fn address_line_2(&self) -> Option<&str> {
        self.address_line_2.as_deref()
    }

    pub fn latitude(&self) -> Option<f64> {
        self.latitude_e7
            .map(|value| f64::from(value) / COORDINATE_SCALE)
    }

    pub fn longitude(&self) -> Option<f64> {
        self.longitude_e7
            .map(|value| f64::from(value) / COORDINATE_SCALE)
    }

    pub fn latitude_e7(&self) -> Option<i32> {
        self.latitude_e7
    }

    pub fn longitude_e7(&self) -> Option<i32> {
        self.longitude_e7
    }

    pub fn is_default(&self) -> bool {
        self.is_default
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

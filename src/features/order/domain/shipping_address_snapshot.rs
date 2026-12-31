use super::error::OrderDomainError;

const FIELD_MAX: usize = 160;
const ADDRESS_LINE_MAX: usize = 240;
const COORDINATE_SCALE: f64 = 10_000_000.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShippingAddressSnapshot {
    recipient: String,
    phone: String,
    country: String,
    region: Option<String>,
    city: String,
    postal_code: Option<String>,
    address_line_1: String,
    address_line_2: Option<String>,
    latitude_e7: Option<i32>,
    longitude_e7: Option<i32>,
}

impl ShippingAddressSnapshot {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        recipient: impl Into<String>,
        phone: impl Into<String>,
        country: impl Into<String>,
        region: Option<String>,
        city: impl Into<String>,
        postal_code: Option<String>,
        address_line_1: impl Into<String>,
        address_line_2: Option<String>,
        latitude: Option<f64>,
        longitude: Option<f64>,
    ) -> std::result::Result<Self, OrderDomainError> {
        let recipient = recipient.into().trim().to_owned();
        let phone = phone.into().trim().to_owned();
        let country = country.into().trim().to_owned();
        let region = region
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty());
        let city = city.into().trim().to_owned();
        let postal_code = postal_code
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty());
        let address_line_1 = address_line_1.into().trim().to_owned();
        let address_line_2 = address_line_2
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty());

        if recipient.is_empty()
            || recipient.chars().count() > FIELD_MAX
            || phone.is_empty()
            || phone.chars().count() > 32
            || country.is_empty()
            || country.chars().count() > FIELD_MAX
            || city.is_empty()
            || city.chars().count() > FIELD_MAX
            || region
                .as_ref()
                .is_some_and(|value| value.chars().count() > FIELD_MAX)
            || postal_code
                .as_ref()
                .is_some_and(|value| value.chars().count() > 32)
            || address_line_1.is_empty()
            || address_line_1.chars().count() > ADDRESS_LINE_MAX
            || address_line_2
                .as_ref()
                .is_some_and(|value| value.chars().count() > ADDRESS_LINE_MAX)
        {
            return Err(OrderDomainError::InvalidShippingAddress);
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
            _ => return Err(OrderDomainError::InvalidCoordinates),
        };

        Ok(Self {
            recipient,
            phone,
            country,
            region,
            city,
            postal_code,
            address_line_1,
            address_line_2,
            latitude_e7,
            longitude_e7,
        })
    }

    pub fn recipient(&self) -> &str {
        &self.recipient
    }

    pub fn phone(&self) -> &str {
        &self.phone
    }

    pub fn country(&self) -> &str {
        &self.country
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
}

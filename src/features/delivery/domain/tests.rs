use chrono::{Duration, TimeZone, Utc};
use uuid::Uuid;

use super::{DeliveryAddress, DeliveryAddressError};

fn valid_address(now: chrono::DateTime<Utc>) -> DeliveryAddress {
    DeliveryAddress::new(
        Uuid::new_v4(),
        Some("  Home  ".to_owned()),
        "  Jane Doe  ",
        " +1 555 0100 ",
        "us",
        Some("  California ".to_owned()),
        "  San Francisco ",
        Some(" 94105 ".to_owned()),
        " 1 Market Street ",
        Some(" Apt 4 ".to_owned()),
        Some(37.7936),
        Some(-122.3965),
        true,
        now,
    )
    .expect("valid address")
}

#[test]
fn normalizes_address_fields_and_coordinates() {
    let now = Utc.with_ymd_and_hms(2026, 12, 31, 12, 0, 0).unwrap();
    let address = valid_address(now);

    assert_eq!(address.label(), Some("Home"));
    assert_eq!(address.recipient_name(), "Jane Doe");
    assert_eq!(address.country_code(), "US");
    assert_eq!(address.region(), Some("California"));
    assert_eq!(address.city(), "San Francisco");
    assert_eq!(address.postal_code(), Some("94105"));
    assert_eq!(address.address_line_1(), "1 Market Street");
    assert_eq!(address.address_line_2(), Some("Apt 4"));
    assert_eq!(address.latitude(), Some(37.7936));
    assert_eq!(address.longitude(), Some(-122.3965));
    assert!(address.is_default());
}

#[test]
fn rejects_coordinates_when_only_one_is_provided() {
    let now = Utc::now();
    let result = DeliveryAddress::new(
        Uuid::new_v4(),
        None,
        "Jane",
        "+15550100",
        "US",
        None,
        "San Francisco",
        None,
        "1 Market Street",
        None,
        Some(37.0),
        None,
        false,
        now,
    );

    assert_eq!(
        result.unwrap_err(),
        DeliveryAddressError::InvalidCoordinates
    );
}

#[test]
fn rejects_out_of_range_and_non_finite_coordinates() {
    let now = Utc::now();
    for (latitude, longitude) in [
        (Some(91.0), Some(0.0)),
        (Some(0.0), Some(181.0)),
        (Some(f64::NAN), Some(0.0)),
        (Some(0.0), Some(f64::INFINITY)),
    ] {
        let result = DeliveryAddress::new(
            Uuid::new_v4(),
            None,
            "Jane",
            "+15550100",
            "US",
            None,
            "San Francisco",
            None,
            "1 Market Street",
            None,
            latitude,
            longitude,
            false,
            now,
        );
        assert_eq!(
            result.unwrap_err(),
            DeliveryAddressError::InvalidCoordinates
        );
    }
}

#[test]
fn rejects_invalid_country_code_and_empty_required_fields() {
    let now = Utc::now();
    let country = DeliveryAddress::new(
        Uuid::new_v4(),
        None,
        "Jane",
        "+15550100",
        "USA",
        None,
        "San Francisco",
        None,
        "1 Market Street",
        None,
        None,
        None,
        false,
        now,
    );
    assert_eq!(
        country.unwrap_err(),
        DeliveryAddressError::InvalidCountryCode
    );

    let city = DeliveryAddress::new(
        Uuid::new_v4(),
        None,
        "Jane",
        "+15550100",
        "US",
        None,
        "   ",
        None,
        "1 Market Street",
        None,
        None,
        None,
        false,
        now,
    );
    assert_eq!(city.unwrap_err(), DeliveryAddressError::InvalidCity);
}

#[test]
fn reconstitution_rejects_inconsistent_timestamps() {
    let now = Utc::now();
    let address = valid_address(now);
    let result = DeliveryAddress::reconstitute(
        address.id(),
        address.owner_user_id(),
        address.label().map(str::to_owned),
        address.recipient_name().to_owned(),
        address.recipient_phone().to_owned(),
        address.country_code().to_owned(),
        address.region().map(str::to_owned),
        address.city().to_owned(),
        address.postal_code().map(str::to_owned),
        address.address_line_1().to_owned(),
        address.address_line_2().map(str::to_owned),
        address.latitude_e7(),
        address.longitude_e7(),
        address.is_default(),
        now,
        now - Duration::seconds(1),
    );

    assert_eq!(result.unwrap_err(), DeliveryAddressError::InvalidTimestamps);
}


#[cfg(test)]
mod delivery_quotes;

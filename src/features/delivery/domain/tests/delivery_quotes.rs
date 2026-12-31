use chrono::Utc;
use uuid::Uuid;

use crate::features::delivery::domain::{
    DeliveryAddress, DeliveryCoverageRule, DeliveryCoverageRuleError, DeliveryMethod,
    DeliveryMethodError,
};

fn address() -> DeliveryAddress {
    DeliveryAddress::new(
        Uuid::new_v4(),
        None,
        "Jane Doe",
        "+15550100",
        "US",
        Some("California".to_owned()),
        "San Francisco",
        Some("94105".to_owned()),
        "1 Market Street",
        None,
        None,
        None,
        false,
        Utc::now(),
    )
    .expect("valid address")
}

#[test]
fn delivery_method_validates_currency_fee_and_eta() {
    let now = Utc::now();
    assert!(DeliveryMethod::new("same-day", "Same day", 500, "usd", 0, 0, true, now).is_ok());
    assert_eq!(
        DeliveryMethod::new("same-day", "Same day", -1, "USD", 0, 0, true, now).unwrap_err(),
        DeliveryMethodError::InvalidFee
    );
    assert_eq!(
        DeliveryMethod::new("same-day", "Same day", 500, "US", 0, 0, true, now).unwrap_err(),
        DeliveryMethodError::InvalidCurrency
    );
    assert_eq!(
        DeliveryMethod::new("same-day", "Same day", 500, "USD", 3, 2, true, now).unwrap_err(),
        DeliveryMethodError::InvalidEta
    );
}

#[test]
fn most_specific_coverage_rule_matches_destination() {
    let destination = address();
    let now = Utc::now();
    let method_id = Uuid::new_v4();

    let country_rule =
        DeliveryCoverageRule::new(method_id, "US", None, None, None, 0, true, now)
            .expect("valid country rule");
    let city_rule = DeliveryCoverageRule::new(
        method_id,
        "US",
        Some("California".to_owned()),
        Some("San Francisco".to_owned()),
        None,
        0,
        true,
        now,
    )
    .expect("valid city rule");
    let postal_rule = DeliveryCoverageRule::new(
        method_id,
        "US",
        Some("California".to_owned()),
        Some("San Francisco".to_owned()),
        Some("941".to_owned()),
        0,
        true,
        now,
    )
    .expect("valid postal rule");

    assert!(country_rule.matches(&destination));
    assert!(city_rule.matches(&destination));
    assert!(postal_rule.matches(&destination));
    assert!(postal_rule.specificity() > city_rule.specificity());
    assert!(city_rule.specificity() > country_rule.specificity());
}

#[test]
fn coverage_rule_rejects_invalid_country_and_priority() {
    let now = Utc::now();
    assert_eq!(
        DeliveryCoverageRule::new(Uuid::new_v4(), "USA", None, None, None, 0, true, now)
            .unwrap_err(),
        DeliveryCoverageRuleError::InvalidCountryCode
    );
    assert_eq!(
        DeliveryCoverageRule::new(Uuid::new_v4(), "US", None, None, None, -1, true, now)
            .unwrap_err(),
        DeliveryCoverageRuleError::InvalidPriority
    );
}

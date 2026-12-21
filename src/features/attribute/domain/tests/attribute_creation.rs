use chrono::Utc;

use crate::features::attribute::domain::{
    attribute::Attribute,
    error::AttributeError,
    value_objects::{
        AttributeCode, AttributeDataType, AttributeId, AttributeStatus, AttributeTitleEn,
        AttributeTitleFa, AttributeUnit,
    },
};

fn create_attribute(
    data_type: AttributeDataType,
    unit: Option<AttributeUnit>,
) -> Result<Attribute, AttributeError> {
    Attribute::create(
        AttributeId::new(),
        AttributeCode::new("color")?,
        AttributeTitleFa::new("رنگ")?,
        AttributeTitleEn::new("Color")?,
        None,
        data_type,
        unit,
        Utc::now(),
    )
}

#[test]
fn should_create_text_attribute_as_draft() {
    let attribute = create_attribute(AttributeDataType::Text, None).unwrap();

    assert_eq!(attribute.data_type(), AttributeDataType::Text);
    assert_eq!(attribute.status(), AttributeStatus::Draft);
    assert!(attribute.options().is_empty());
    assert!(attribute.unit().is_none());
}

#[test]
fn should_create_number_attribute_with_unit() {
    let unit = AttributeUnit::new("kg").unwrap();

    let attribute = create_attribute(AttributeDataType::Number, Some(unit)).unwrap();

    assert_eq!(attribute.data_type(), AttributeDataType::Number);
    assert_eq!(attribute.unit().unwrap().as_str(), "kg");
}

#[test]
fn should_create_select_attribute_without_options() {
    let attribute = create_attribute(AttributeDataType::Select, None).unwrap();

    assert_eq!(attribute.data_type(), AttributeDataType::Select);
    assert_eq!(attribute.status(), AttributeStatus::Draft);
    assert!(attribute.options().is_empty());
}

#[test]
fn should_create_multiselect_attribute_without_options() {
    let attribute = create_attribute(AttributeDataType::MultiSelect, None).unwrap();

    assert_eq!(attribute.data_type(), AttributeDataType::MultiSelect);
    assert!(attribute.options().is_empty());
}

#[test]
fn should_reject_unit_for_text_attribute() {
    let unit = AttributeUnit::new("kg").unwrap();

    let result = create_attribute(AttributeDataType::Text, Some(unit));

    assert_eq!(result, Err(AttributeError::UnitNotSupported));
}

#[test]
fn should_reject_unit_for_boolean_attribute() {
    let unit = AttributeUnit::new("kg").unwrap();

    let result = create_attribute(AttributeDataType::Boolean, Some(unit));

    assert_eq!(result, Err(AttributeError::UnitNotSupported));
}

#[test]
fn should_normalize_empty_description_to_none() {
    let attribute = Attribute::create(
        AttributeId::new(),
        AttributeCode::new("color").unwrap(),
        AttributeTitleFa::new("رنگ").unwrap(),
        AttributeTitleEn::new("Color").unwrap(),
        Some("   ".to_owned()),
        AttributeDataType::Select,
        None,
        Utc::now(),
    )
    .unwrap();

    assert_eq!(attribute.description(), None);
}

#[test]
fn should_trim_description() {
    let attribute = Attribute::create(
        AttributeId::new(),
        AttributeCode::new("color").unwrap(),
        AttributeTitleFa::new("رنگ").unwrap(),
        AttributeTitleEn::new("Color").unwrap(),
        Some("  Product color  ".to_owned()),
        AttributeDataType::Select,
        None,
        Utc::now(),
    )
    .unwrap();

    assert_eq!(attribute.description(), Some("Product color"));
}

#[test]
fn should_reject_description_longer_than_1000_characters() {
    let description = "a".repeat(1001);

    let result = Attribute::create(
        AttributeId::new(),
        AttributeCode::new("color").unwrap(),
        AttributeTitleFa::new("رنگ").unwrap(),
        AttributeTitleEn::new("Color").unwrap(),
        Some(description),
        AttributeDataType::Text,
        None,
        Utc::now(),
    );

    assert_eq!(result, Err(AttributeError::DescriptionTooLong));
}

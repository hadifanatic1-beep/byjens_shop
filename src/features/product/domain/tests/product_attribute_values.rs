use chrono::{TimeZone, Utc};

use crate::{
    features::product::domain::{Product, ProductAttributeValue, ProductError, ProductId},
    shared::kernel::{
        AttributeId, AttributeOptionId, ProductTypeAxisConfigVersionId, ProductTypeId,
    },
};

fn now() -> chrono::DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0).unwrap()
}

fn product() -> Product {
    Product::create(
        ProductId::new(),
        "گوشی هوشمند",
        "Smartphone",
        "smartphone",
        None,
        ProductTypeId::new(),
        ProductTypeAxisConfigVersionId::new(),
        now(),
    )
    .unwrap()
}

#[test]
fn should_create_value_with_option() {
    let attribute_id = AttributeId::new();
    let option_id = AttributeOptionId::new();

    let value = ProductAttributeValue::with_option(attribute_id, option_id);

    assert_eq!(value.attribute_id(), attribute_id);
    assert_eq!(value.option_id(), Some(option_id));
    assert_eq!(value.value(), None);
}

#[test]
fn should_trim_free_value_on_creation() {
    let value =
        ProductAttributeValue::with_value(AttributeId::new(), "  18 months warranty  ").unwrap();

    assert_eq!(value.value(), Some("18 months warranty"));
    assert_eq!(value.option_id(), None);
}

#[test]
fn should_reject_empty_free_value() {
    let result = ProductAttributeValue::with_value(AttributeId::new(), "   ");

    assert!(matches!(result, Err(ProductError::EmptyAttributeValue)));
}

#[test]
fn should_reject_free_value_exceeding_max_length() {
    let result = ProductAttributeValue::with_value(AttributeId::new(), "a".repeat(1001));

    assert!(matches!(
        result,
        Err(ProductError::AttributeValueTooLong { max: 1000 })
    ));
}

#[test]
fn should_reconstitute_value_with_option() {
    let attribute_id = AttributeId::new();
    let option_id = AttributeOptionId::new();

    let value = ProductAttributeValue::reconstitute(attribute_id, Some(option_id), None).unwrap();

    assert_eq!(value.option_id(), Some(option_id));
    assert_eq!(value.value(), None);
}

#[test]
fn should_reject_reconstituted_value_with_both_option_and_value() {
    let result = ProductAttributeValue::reconstitute(
        AttributeId::new(),
        Some(AttributeOptionId::new()),
        Some("red".to_owned()),
    );

    assert!(matches!(result, Err(ProductError::InvalidAttributeValue)));
}

#[test]
fn should_reject_reconstituted_value_with_neither_option_nor_value() {
    let result = ProductAttributeValue::reconstitute(AttributeId::new(), None, None);

    assert!(matches!(result, Err(ProductError::InvalidAttributeValue)));
}

#[test]
fn should_add_attribute_value_to_product() {
    let mut product = product();
    let attribute_id = AttributeId::new();

    product
        .add_attribute_value(ProductAttributeValue::with_option(
            attribute_id,
            AttributeOptionId::new(),
        ))
        .unwrap();

    assert_eq!(product.attribute_values().len(), 1);
    assert_eq!(product.attribute_values()[0].attribute_id(), attribute_id);
}

#[test]
fn should_reject_duplicate_attribute_value_on_product() {
    let mut product = product();
    let attribute_id = AttributeId::new();

    product
        .add_attribute_value(
            ProductAttributeValue::with_value(attribute_id, "18 months warranty").unwrap(),
        )
        .unwrap();

    let result = product.add_attribute_value(
        ProductAttributeValue::with_value(attribute_id, "24 months warranty").unwrap(),
    );

    assert!(matches!(result, Err(ProductError::DuplicateAttributeValue)));
    assert_eq!(product.attribute_values().len(), 1);
    assert_eq!(
        product.attribute_values()[0].value(),
        Some("18 months warranty")
    );
}

#[test]
fn should_change_existing_attribute_value() {
    let mut product = product();
    let attribute_id = AttributeId::new();

    product
        .add_attribute_value(
            ProductAttributeValue::with_value(attribute_id, "18 months warranty").unwrap(),
        )
        .unwrap();

    product
        .change_attribute_value(
            ProductAttributeValue::with_value(attribute_id, "24 months warranty").unwrap(),
        )
        .unwrap();

    assert_eq!(product.attribute_values().len(), 1);
    assert_eq!(
        product.attribute_values()[0].value(),
        Some("24 months warranty")
    );
}

#[test]
fn should_reject_changing_missing_attribute_value() {
    let mut product = product();

    let result = product.change_attribute_value(
        ProductAttributeValue::with_value(AttributeId::new(), "value").unwrap(),
    );

    assert!(matches!(result, Err(ProductError::AttributeValueNotFound)));
}

#[test]
fn should_add_attribute_value_via_set_when_missing() {
    let mut product = product();
    let attribute_id = AttributeId::new();

    product.set_attribute_value(
        ProductAttributeValue::with_value(attribute_id, "18 months warranty").unwrap(),
    );

    assert_eq!(product.attribute_values().len(), 1);
    assert_eq!(
        product.attribute_values()[0].value(),
        Some("18 months warranty")
    );
}

#[test]
fn should_replace_attribute_value_via_set_when_present() {
    let mut product = product();
    let attribute_id = AttributeId::new();
    let option_id = AttributeOptionId::new();

    product.set_attribute_value(
        ProductAttributeValue::with_value(attribute_id, "18 months warranty").unwrap(),
    );
    product.set_attribute_value(ProductAttributeValue::with_option(attribute_id, option_id));

    assert_eq!(product.attribute_values().len(), 1);
    assert_eq!(product.attribute_values()[0].option_id(), Some(option_id));
    assert_eq!(product.attribute_values()[0].value(), None);
}

#[test]
fn should_remove_attribute_value_from_product() {
    let mut product = product();
    let attribute_id = AttributeId::new();

    product
        .add_attribute_value(
            ProductAttributeValue::with_value(attribute_id, "18 months warranty").unwrap(),
        )
        .unwrap();

    product.remove_attribute_value(attribute_id).unwrap();

    assert!(product.attribute_values().is_empty());
}

#[test]
fn should_reject_removing_missing_attribute_value() {
    let mut product = product();

    let result = product.remove_attribute_value(AttributeId::new());

    assert!(matches!(result, Err(ProductError::AttributeValueNotFound)));
}

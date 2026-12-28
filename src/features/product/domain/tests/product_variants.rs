use chrono::{TimeZone, Utc};

use crate::{
    features::product::domain::{
        ProductError, ProductId, ProductVariant, ProductVariantId, VariantAttributeOption,
        canonical_combination_key, normalize_variant_sku,
    },
    shared::kernel::{AttributeId, AttributeOptionId},
};

fn now() -> chrono::DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0).unwrap()
}

fn option(attribute_id: AttributeId, option_id: AttributeOptionId) -> VariantAttributeOption {
    VariantAttributeOption {
        attribute_id,
        option_id,
    }
}

fn variant(
    sku: Option<String>,
    price_minor: i64,
    stock_quantity: i64,
    combination: Vec<VariantAttributeOption>,
) -> Result<ProductVariant, ProductError> {
    ProductVariant::create(
        ProductVariantId::new(),
        ProductId::new(),
        sku,
        price_minor,
        stock_quantity,
        combination,
        now(),
    )
}

#[test]
fn should_create_variant_and_sort_combination_canonically() {
    let first_attribute = AttributeId::from_uuid(
        uuid::Uuid::parse_str("00000000-0000-0000-0000-000000000001").unwrap(),
    );
    let second_attribute = AttributeId::from_uuid(
        uuid::Uuid::parse_str("00000000-0000-0000-0000-000000000002").unwrap(),
    );
    let first_option = AttributeOptionId::new();
    let second_option = AttributeOptionId::new();

    // Input in reverse canonical order.
    let variant = variant(
        Some("IPHONE-256".to_owned()),
        12_990_000,
        5,
        vec![
            option(second_attribute, second_option),
            option(first_attribute, first_option),
        ],
    )
    .unwrap();

    assert_eq!(variant.sku(), Some("IPHONE-256"));
    assert_eq!(variant.price_minor(), 12_990_000);
    assert_eq!(variant.stock_quantity(), 5);
    assert_eq!(
        variant.combination()[0].attribute_id,
        first_attribute,
        "combination is stored sorted by attribute id"
    );
    assert_eq!(
        variant.combination_key(),
        format!(
            "{}:{};{}:{}",
            first_attribute.value(),
            first_option.value(),
            second_attribute.value(),
            second_option.value()
        )
    );
}

#[test]
fn combination_key_is_independent_of_input_order() {
    let first_attribute = AttributeId::new();
    let second_attribute = AttributeId::new();
    let first_option = AttributeOptionId::new();
    let second_option = AttributeOptionId::new();

    let forward = vec![
        option(first_attribute, first_option),
        option(second_attribute, second_option),
    ];
    let shuffled = vec![forward[1], forward[0]];

    assert_eq!(
        canonical_combination_key(&forward),
        canonical_combination_key(&shuffled)
    );
}

#[test]
fn should_normalize_sku_by_trimming_and_mapping_empty_to_none() {
    assert_eq!(normalize_variant_sku(None).unwrap(), None);
    assert_eq!(normalize_variant_sku(Some("   ".to_owned())).unwrap(), None);
    assert_eq!(
        normalize_variant_sku(Some("  ABC-1  ".to_owned())).unwrap(),
        Some("ABC-1".to_owned()),
        "original casing is preserved after trimming"
    );

    let too_long = "a".repeat(65);
    assert!(matches!(
        normalize_variant_sku(Some(too_long)),
        Err(ProductError::VariantSkuTooLong { max: 64 })
    ));

    let exactly_max = "a".repeat(64);
    assert_eq!(
        normalize_variant_sku(Some(exactly_max.clone())).unwrap(),
        Some(exactly_max)
    );
}

#[test]
fn should_reject_negative_price_and_stock() {
    let combination = vec![option(AttributeId::new(), AttributeOptionId::new())];

    assert!(matches!(
        variant(None, -1, 0, combination.clone()),
        Err(ProductError::InvalidPrice)
    ));
    assert!(matches!(
        variant(None, 0, -1, combination),
        Err(ProductError::InvalidStockQuantity)
    ));
}

#[test]
fn should_reject_empty_or_duplicate_attribute_combination() {
    assert!(matches!(
        variant(None, 0, 0, Vec::new()),
        Err(ProductError::EmptyVariantCombination)
    ));

    let attribute_id = AttributeId::new();
    let combination = vec![
        option(attribute_id, AttributeOptionId::new()),
        option(attribute_id, AttributeOptionId::new()),
    ];
    assert!(matches!(
        variant(None, 0, 0, combination),
        Err(ProductError::DuplicateVariantAttribute)
    ));
}

#[test]
fn should_update_price_stock_and_sku_independently() {
    let mut variant = variant(
        None,
        100,
        3,
        vec![option(AttributeId::new(), AttributeOptionId::new())],
    )
    .unwrap();

    variant.change_price(250).unwrap();
    variant.change_stock_quantity(0).unwrap();
    variant.change_sku(Some("  NEW-SKU  ".to_owned())).unwrap();
    assert_eq!(variant.price_minor(), 250);
    assert_eq!(variant.stock_quantity(), 0);
    assert_eq!(variant.sku(), Some("NEW-SKU"));

    variant.change_sku(Some("   ".to_owned())).unwrap();
    assert_eq!(variant.sku(), None);

    assert!(matches!(
        variant.change_price(-5),
        Err(ProductError::InvalidPrice)
    ));
    assert!(matches!(
        variant.change_stock_quantity(-5),
        Err(ProductError::InvalidStockQuantity)
    ));
}

use chrono::{TimeZone, Utc};

use crate::features::product::domain::{Product, ProductError, ProductId};

fn now() -> chrono::DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0).unwrap()
}

#[test]
fn should_create_product_with_valid_data() {
    let product = Product::create(
        ProductId::new(),
        "گوشی هوشمند",
        "Smartphone",
        "smartphone",
        Some("A smartphone".to_string()),
        now(),
    )
    .unwrap();

    assert_eq!(product.title_fa().as_str(), "گوشی هوشمند");
    assert_eq!(product.title_en().as_str(), "Smartphone");
    assert_eq!(product.slug().as_str(), "smartphone");
    assert_eq!(product.description(), Some("A smartphone"));
    assert_eq!(product.created_at(), product.updated_at());
}

#[test]
fn should_reject_empty_title_fa() {
    let result = Product::create(
        ProductId::new(),
        "   ",
        "Smartphone",
        "smartphone",
        None,
        now(),
    );

    assert!(matches!(result, Err(ProductError::TitleFa(_))));
}

#[test]
fn should_reject_title_en_exceeding_max_length() {
    let result = Product::create(
        ProductId::new(),
        "گوشی هوشمند",
        "a".repeat(101),
        "smartphone",
        None,
        now(),
    );

    assert!(matches!(result, Err(ProductError::TitleEn(_))));
}

#[test]
fn should_reject_invalid_slug() {
    let result = Product::create(
        ProductId::new(),
        "گوشی هوشمند",
        "Smartphone",
        "Smart Phone",
        None,
        now(),
    );

    assert!(matches!(result, Err(ProductError::Slug(_))));
}

#[test]
fn should_trim_titles_and_slug() {
    let product = Product::create(
        ProductId::new(),
        "  گوشی هوشمند  ",
        "  Smartphone  ",
        "  smartphone  ",
        None,
        now(),
    )
    .unwrap();

    assert_eq!(product.title_fa().as_str(), "گوشی هوشمند");
    assert_eq!(product.title_en().as_str(), "Smartphone");
    assert_eq!(product.slug().as_str(), "smartphone");
}

#[test]
fn should_change_product_fields() {
    let mut product = Product::create(
        ProductId::new(),
        "گوشی هوشمند",
        "Smartphone",
        "smartphone",
        None,
        now(),
    )
    .unwrap();

    product.change_title_fa("لپ‌تاپ").unwrap();
    product.change_title_en("Laptop").unwrap();
    product.change_slug("laptop").unwrap();
    product
        .change_description(Some("A laptop".to_string()))
        .unwrap();

    assert_eq!(product.title_fa().as_str(), "لپ‌تاپ");
    assert_eq!(product.title_en().as_str(), "Laptop");
    assert_eq!(product.slug().as_str(), "laptop");
    assert_eq!(product.description(), Some("A laptop"));
}

#[test]
fn should_keep_previous_value_when_change_fails() {
    let mut product = Product::create(
        ProductId::new(),
        "گوشی هوشمند",
        "Smartphone",
        "smartphone",
        None,
        now(),
    )
    .unwrap();

    assert!(product.change_slug("Invalid Slug").is_err());
    assert_eq!(product.slug().as_str(), "smartphone");
}

#[test]
fn should_trim_description_on_creation() {
    let product = Product::create(
        ProductId::new(),
        "گوشی هوشمند",
        "Smartphone",
        "smartphone",
        Some("  A smartphone  ".to_string()),
        now(),
    )
    .unwrap();

    assert_eq!(product.description(), Some("A smartphone"));
}

#[test]
fn should_store_none_for_blank_description() {
    let product = Product::create(
        ProductId::new(),
        "گوشی هوشمند",
        "Smartphone",
        "smartphone",
        Some("   ".to_string()),
        now(),
    )
    .unwrap();

    assert_eq!(product.description(), None);
}

#[test]
fn should_reject_description_exceeding_max_length() {
    let result = Product::create(
        ProductId::new(),
        "گوشی هوشمند",
        "Smartphone",
        "smartphone",
        Some("a".repeat(2001)),
        now(),
    );

    assert!(matches!(
        result,
        Err(ProductError::DescriptionTooLong { max: 2000 })
    ));
}

#[test]
fn should_clear_description_when_changed_to_blank() {
    let mut product = Product::create(
        ProductId::new(),
        "گوشی هوشمند",
        "Smartphone",
        "smartphone",
        Some("A smartphone".to_string()),
        now(),
    )
    .unwrap();

    product.change_description(Some("   ".to_string())).unwrap();

    assert_eq!(product.description(), None);
}

#[test]
fn should_keep_previous_description_when_change_fails() {
    let mut product = Product::create(
        ProductId::new(),
        "گوشی هوشمند",
        "Smartphone",
        "smartphone",
        Some("A smartphone".to_string()),
        now(),
    )
    .unwrap();

    assert!(product.change_description(Some("a".repeat(2001))).is_err());
    assert_eq!(product.description(), Some("A smartphone"));
}

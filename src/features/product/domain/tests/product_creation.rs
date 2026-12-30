use chrono::{TimeZone, Utc};

use crate::{
    features::product::domain::{Product, ProductError, ProductId, ProductImage},
    shared::kernel::{CategoryId, ProductTypeAxisConfigVersionId, ProductTypeId},
};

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
        ProductTypeId::new(),
        ProductTypeAxisConfigVersionId::new(),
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
        ProductTypeId::new(),
        ProductTypeAxisConfigVersionId::new(),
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
        ProductTypeId::new(),
        ProductTypeAxisConfigVersionId::new(),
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
        ProductTypeId::new(),
        ProductTypeAxisConfigVersionId::new(),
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
        ProductTypeId::new(),
        ProductTypeAxisConfigVersionId::new(),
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
        ProductTypeId::new(),
        ProductTypeAxisConfigVersionId::new(),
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
        ProductTypeId::new(),
        ProductTypeAxisConfigVersionId::new(),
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
        ProductTypeId::new(),
        ProductTypeAxisConfigVersionId::new(),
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
        ProductTypeId::new(),
        ProductTypeAxisConfigVersionId::new(),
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
        ProductTypeId::new(),
        ProductTypeAxisConfigVersionId::new(),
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
        ProductTypeId::new(),
        ProductTypeAxisConfigVersionId::new(),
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
        ProductTypeId::new(),
        ProductTypeAxisConfigVersionId::new(),
        now(),
    )
    .unwrap();

    assert!(product.change_description(Some("a".repeat(2001))).is_err());
    assert_eq!(product.description(), Some("A smartphone"));
}

#[test]
fn should_set_category_price_stock_and_images() {
    let mut product = Product::create(
        ProductId::new(),
        "گوشی هوشمند",
        "Smartphone",
        "smartphone",
        None,
        ProductTypeId::new(),
        ProductTypeAxisConfigVersionId::new(),
        now(),
    )
    .unwrap();

    let category_id = CategoryId::new();
    let other_category_id = CategoryId::new();
    product.set_categories(vec![category_id, other_category_id, category_id]);
    product.change_price(12_990_000, "irr").unwrap();
    product.change_stock_quantity(25).unwrap();
    product
        .set_images(vec![
            ProductImage::new("https://example.com/phone.png", Some("Front".to_string())).unwrap(),
        ])
        .unwrap();

    // Duplicates are dropped, first-seen order is preserved.
    assert_eq!(product.category_ids(), [category_id, other_category_id]);
    assert!(product.has_category(category_id));
    assert!(!product.has_category(CategoryId::new()));
    assert_eq!(product.price_minor(), 12_990_000);
    assert_eq!(product.currency(), "IRR");
    assert_eq!(product.stock_quantity(), 25);
    assert_eq!(product.images().len(), 1);
    assert_eq!(product.images()[0].url(), "https://example.com/phone.png");
    assert_eq!(product.images()[0].alt_text(), Some("Front"));
}

#[test]
fn should_reject_negative_price_and_stock() {
    let mut product = Product::create(
        ProductId::new(),
        "گوشی هوشمند",
        "Smartphone",
        "smartphone",
        None,
        ProductTypeId::new(),
        ProductTypeAxisConfigVersionId::new(),
        now(),
    )
    .unwrap();

    assert!(matches!(
        product.change_price(-1, "IRR"),
        Err(ProductError::InvalidPrice)
    ));
    assert!(matches!(
        product.change_stock_quantity(-1),
        Err(ProductError::InvalidStockQuantity)
    ));
    assert_eq!(product.price_minor(), 0);
    assert_eq!(product.stock_quantity(), 0);
}

#[test]
fn should_reject_invalid_currency() {
    let mut product = Product::create(
        ProductId::new(),
        "گوشی هوشمند",
        "Smartphone",
        "smartphone",
        None,
        ProductTypeId::new(),
        ProductTypeAxisConfigVersionId::new(),
        now(),
    )
    .unwrap();

    assert!(matches!(
        product.change_price(100, "RIAL"),
        Err(ProductError::InvalidCurrency)
    ));
    assert!(matches!(
        product.change_price(100, "12"),
        Err(ProductError::InvalidCurrency)
    ));
    assert_eq!(product.currency(), "IRR");
}

#[test]
fn should_reject_invalid_and_duplicate_images() {
    let mut product = Product::create(
        ProductId::new(),
        "گوشی هوشمند",
        "Smartphone",
        "smartphone",
        None,
        ProductTypeId::new(),
        ProductTypeAxisConfigVersionId::new(),
        now(),
    )
    .unwrap();

    assert!(matches!(
        ProductImage::new("not-a-url", None),
        Err(ProductError::InvalidImageUrl)
    ));
    assert!(matches!(
        ProductImage::new("//evil.example.com/x.png", None),
        Err(ProductError::InvalidImageUrl)
    ));

    let image = ProductImage::new("/images/phone.png", None).unwrap();
    let result = product.set_images(vec![image.clone(), image]);

    assert!(matches!(result, Err(ProductError::DuplicateImage)));
    assert!(product.images().is_empty());
}

#[test]
fn should_bind_product_to_axis_config_version_on_creation() {
    let product_type_id = ProductTypeId::new();
    let version_id = ProductTypeAxisConfigVersionId::new();

    let product = Product::create(
        ProductId::new(),
        "گوشی هوشمند",
        "Smartphone",
        "smartphone",
        None,
        product_type_id,
        version_id,
        now(),
    )
    .unwrap();

    assert_eq!(product.product_type_id(), product_type_id);
    assert_eq!(product.axis_config_version_id(), version_id);
}

#[test]
fn should_keep_axis_config_version_through_details_updates() {
    let version_id = ProductTypeAxisConfigVersionId::new();

    let mut product = Product::create(
        ProductId::new(),
        "گوشی هوشمند",
        "Smartphone",
        "smartphone",
        None,
        ProductTypeId::new(),
        version_id,
        now(),
    )
    .unwrap();

    product.change_title_fa("گوشی جدید").unwrap();
    product.change_title_en("New Smartphone").unwrap();
    product.change_slug("new-smartphone").unwrap();
    product
        .change_description(Some("Updated".to_string()))
        .unwrap();
    product.change_price(1_000, "IRR").unwrap();
    product.change_stock_quantity(5).unwrap();

    assert_eq!(product.axis_config_version_id(), version_id);
}

#[test]
fn should_reconstitute_product_with_exact_axis_config_version() {
    use crate::features::product::domain::{ProductSlug, ProductTitleEn, ProductTitleFa};

    let version_id = ProductTypeAxisConfigVersionId::new();

    let product = Product::reconstitute(
        ProductId::new(),
        ProductTitleFa::new("گوشی هوشمند").unwrap(),
        ProductTitleEn::new("Smartphone").unwrap(),
        ProductSlug::new("smartphone").unwrap(),
        None,
        Vec::new(),
        ProductTypeId::new(),
        version_id,
        0,
        "IRR".to_owned(),
        0,
        Vec::new(),
        Vec::new(),
        now(),
        now(),
    );

    assert_eq!(product.axis_config_version_id(), version_id);
}

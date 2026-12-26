use chrono::Utc;

use super::super::{
    ProductType, ProductTypeCode, ProductTypeCodeError, ProductTypeError, ProductTypeId,
    ProductTypeStatus, ProductTypeTitleEn, ProductTypeTitleFa,
};

fn create(description: Option<String>) -> Result<ProductType, ProductTypeError> {
    ProductType::create(
        ProductTypeId::new(),
        ProductTypeCode::new("smartphone")?,
        ProductTypeTitleFa::new("گوشی")?,
        ProductTypeTitleEn::new("Smartphone")?,
        description,
        Utc::now(),
    )
}

#[test]
fn should_create_product_type_in_draft_status() {
    let product_type = create(None).expect("valid product type");

    assert_eq!(product_type.status(), ProductTypeStatus::Draft);
    assert_eq!(product_type.created_at(), product_type.updated_at());
    assert_eq!(product_type.code().as_str(), "smartphone");
}

#[test]
fn should_normalize_code_to_lowercase() {
    let code = ProductTypeCode::new("SmartPhone").expect("valid code");

    assert_eq!(code.as_str(), "smartphone");
}

#[test]
fn should_reject_code_with_invalid_format() {
    let result = ProductTypeCode::new("smart phone!");

    assert_eq!(
        result,
        Err(ProductTypeCodeError::InvalidFormat)
    );
}

#[test]
fn should_reject_blank_title() {
    let result = ProductTypeTitleEn::new("   ");

    assert!(result.is_err());
}

#[test]
fn should_trim_description_and_turn_blank_into_none() {
    let trimmed = create(Some("  A phone  ".to_owned())).expect("valid product type");
    assert_eq!(trimmed.description(), Some("A phone"));

    let blank = create(Some("   ".to_owned())).expect("valid product type");
    assert_eq!(blank.description(), None);
}

#[test]
fn should_reject_too_long_description() {
    let result = create(Some("a".repeat(1001)));

    assert_eq!(result, Err(ProductTypeError::DescriptionTooLong));
}

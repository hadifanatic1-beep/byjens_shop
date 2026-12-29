use chrono::{Duration, Utc};

use super::super::{
    ProductType, ProductTypeCode, ProductTypeError, ProductTypeId, ProductTypeStatus,
    ProductTypeTitleEn, ProductTypeTitleFa,
};

fn reconstitute(
    description: Option<String>,
    created_at: chrono::DateTime<Utc>,
    updated_at: chrono::DateTime<Utc>,
) -> Result<ProductType, ProductTypeError> {
    ProductType::reconstitute(
        ProductTypeId::new(),
        ProductTypeCode::new("smartphone")?,
        ProductTypeTitleFa::new("گوشی")?,
        ProductTypeTitleEn::new("Smartphone")?,
        description,
        ProductTypeStatus::Active,
        None,
        created_at,
        updated_at,
    )
}

#[test]
fn should_reconstitute_valid_product_type() {
    let now = Utc::now();

    let product_type =
        reconstitute(Some("A phone".to_owned()), now, now).expect("valid stored product type");

    assert_eq!(product_type.status(), ProductTypeStatus::Active);
    assert_eq!(product_type.description(), Some("A phone"));
}

#[test]
fn should_reject_creation_time_after_update_time() {
    let now = Utc::now();

    let result = reconstitute(None, now + Duration::seconds(1), now);

    assert_eq!(result, Err(ProductTypeError::InvalidStoredTimestamps));
}

#[test]
fn should_reject_untrimmed_stored_description() {
    let now = Utc::now();

    let result = reconstitute(Some("  A phone  ".to_owned()), now, now);

    assert_eq!(result, Err(ProductTypeError::InvalidStoredDescription));
}

#[test]
fn should_reject_empty_stored_description() {
    let now = Utc::now();

    let result = reconstitute(Some(String::new()), now, now);

    assert_eq!(result, Err(ProductTypeError::InvalidStoredDescription));
}

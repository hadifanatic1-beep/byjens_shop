use chrono::{Duration, Utc};

use super::super::{
    AxisConfigVersionId, ProductType, ProductTypeCode, ProductTypeError, ProductTypeId,
    ProductTypeStatus, ProductTypeTitleEn, ProductTypeTitleFa,
};

fn draft() -> ProductType {
    let now = Utc::now();
    ProductType::create(
        ProductTypeId::new(),
        ProductTypeCode::new("smartphone").unwrap(),
        ProductTypeTitleFa::new("گوشی").unwrap(),
        ProductTypeTitleEn::new("Smartphone").unwrap(),
        None,
        now,
    )
    .unwrap()
}

#[test]
fn should_activate_draft_product_type() {
    let mut product_type = draft();
    let now = product_type.updated_at() + Duration::seconds(1);

    product_type.activate(now).expect("activation succeeds");

    assert_eq!(product_type.status(), ProductTypeStatus::Active);
    assert_eq!(product_type.updated_at(), now);
}

#[test]
fn should_reject_second_activation() {
    let mut product_type = draft();
    let now = product_type.updated_at() + Duration::seconds(1);
    product_type.activate(now).unwrap();

    let result = product_type.activate(now + Duration::seconds(1));

    assert_eq!(result, Err(ProductTypeError::NotDraft));
}

#[test]
fn should_archive_product_type() {
    let mut product_type = draft();
    let now = product_type.updated_at() + Duration::seconds(1);

    product_type.archive(now).expect("archive succeeds");

    assert_eq!(product_type.status(), ProductTypeStatus::Archived);
}

#[test]
fn should_reject_archiving_archived_product_type() {
    let mut product_type = draft();
    let now = product_type.updated_at() + Duration::seconds(1);
    product_type.archive(now).unwrap();

    let result = product_type.archive(now + Duration::seconds(1));

    assert_eq!(result, Err(ProductTypeError::Archived));
}

#[test]
fn should_reject_updating_archived_product_type() {
    let mut product_type = draft();
    let archived_at = product_type.updated_at() + Duration::seconds(1);
    product_type.archive(archived_at).unwrap();

    let result = product_type.update_details(
        Some(ProductTypeTitleFa::new("گوشی").unwrap()),
        None,
        None,
        archived_at + Duration::seconds(1),
    );

    assert_eq!(result, Err(ProductTypeError::Archived));
}

#[test]
fn should_reject_operation_with_earlier_timestamp() {
    let mut product_type = draft();
    let earlier = product_type.updated_at() - Duration::seconds(1);

    let result = product_type.activate(earlier);

    assert_eq!(result, Err(ProductTypeError::InvalidOperationTimestamp));
}

#[test]
fn should_start_without_current_axis_config_version() {
    let product_type = draft();

    assert_eq!(product_type.current_axis_config_version_id(), None);
}

#[test]
fn should_publish_axis_config_version() {
    let mut product_type = draft();
    let now = product_type.updated_at() + Duration::seconds(1);
    let version_id = AxisConfigVersionId::new();

    product_type
        .publish_axis_config_version(version_id, now)
        .expect("publishing succeeds");

    assert_eq!(
        product_type.current_axis_config_version_id(),
        Some(version_id)
    );
    assert_eq!(product_type.updated_at(), now);
}

#[test]
fn should_reject_publishing_for_archived_product_type() {
    let mut product_type = draft();
    let archived_at = product_type.updated_at() + Duration::seconds(1);
    product_type.archive(archived_at).unwrap();

    let result = product_type.publish_axis_config_version(
        AxisConfigVersionId::new(),
        archived_at + Duration::seconds(1),
    );

    assert_eq!(result, Err(ProductTypeError::Archived));
}

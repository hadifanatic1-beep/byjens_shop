use chrono::{Duration, Utc};

use crate::shared::kernel::{AttributeId, ProductTypeId};

use super::super::{
    AxisConfig, AxisConfigError, AxisConfigStatus, AxisConfigVersionId, AxisConfigVersionNo,
};

fn draft() -> AxisConfig {
    AxisConfig::create_draft(
        AxisConfigVersionId::new(),
        ProductTypeId::new(),
        AxisConfigVersionNo::new(1).expect("positive version number"),
        Utc::now(),
    )
}

#[test]
fn should_create_empty_draft() {
    let config = draft();

    assert_eq!(config.status(), AxisConfigStatus::Draft);
    assert!(config.axes().is_empty());
    assert_eq!(config.sealed_at(), None);
}

#[test]
fn should_add_and_remove_axes_in_order() {
    let mut config = draft();
    let first = AttributeId::new();
    let second = AttributeId::new();

    config.add_axis(first).expect("first axis adds");
    config.add_axis(second).expect("second axis adds");
    assert_eq!(config.axes(), &[first, second]);

    config.remove_axis(first).expect("first axis removes");
    assert_eq!(config.axes(), &[second]);
}

#[test]
fn should_reject_duplicate_axis() {
    let mut config = draft();
    let attribute_id = AttributeId::new();

    config.add_axis(attribute_id).expect("axis adds");

    assert_eq!(
        config.add_axis(attribute_id),
        Err(AxisConfigError::DuplicateAxis)
    );
}

#[test]
fn should_reject_removing_missing_axis() {
    let mut config = draft();

    assert_eq!(
        config.remove_axis(AttributeId::new()),
        Err(AxisConfigError::AxisNotFound)
    );
}

#[test]
fn should_seal_empty_draft() {
    let mut config = draft();
    let now = Utc::now();

    config.seal(now).expect("empty draft seals");

    assert_eq!(config.status(), AxisConfigStatus::Sealed);
    assert_eq!(config.sealed_at(), Some(now));
}

#[test]
fn should_seal_non_empty_draft() {
    let mut config = draft();
    let now = Utc::now();
    config
        .add_axis(AttributeId::new())
        .expect("axis adds in draft");

    config.seal(now).expect("non-empty draft seals");

    assert_eq!(config.status(), AxisConfigStatus::Sealed);
    assert_eq!(config.axes().len(), 1);
}

#[test]
fn should_reject_editing_sealed_version() {
    let mut config = draft();
    let attribute_id = AttributeId::new();
    config.add_axis(attribute_id).expect("axis adds in draft");
    config.seal(Utc::now()).expect("draft seals");

    assert_eq!(
        config.add_axis(AttributeId::new()),
        Err(AxisConfigError::AlreadySealed)
    );
    assert_eq!(
        config.remove_axis(attribute_id),
        Err(AxisConfigError::AlreadySealed)
    );
    assert_eq!(config.seal(Utc::now()), Err(AxisConfigError::AlreadySealed));
}

#[test]
fn should_reject_sealing_before_creation() {
    let mut config = draft();

    assert_eq!(
        config.seal(config.created_at() - Duration::seconds(1)),
        Err(AxisConfigError::InvalidOperationTimestamp)
    );
}

#[test]
fn should_reject_non_positive_version_number() {
    assert!(AxisConfigVersionNo::new(0).is_err());
    assert!(AxisConfigVersionNo::new(-1).is_err());
}

#[test]
fn should_reconstitute_sealed_version() {
    let now = Utc::now();
    let attribute_id = AttributeId::new();

    let config = AxisConfig::reconstitute(
        AxisConfigVersionId::new(),
        ProductTypeId::new(),
        AxisConfigVersionNo::new(3).expect("positive version number"),
        AxisConfigStatus::Sealed,
        vec![attribute_id],
        now,
        Some(now),
    )
    .expect("valid stored sealed version");

    assert_eq!(config.version_no().value(), 3);
    assert_eq!(config.axes(), &[attribute_id]);
}

#[test]
fn should_reject_sealed_version_without_sealed_at() {
    let now = Utc::now();

    let result = AxisConfig::reconstitute(
        AxisConfigVersionId::new(),
        ProductTypeId::new(),
        AxisConfigVersionNo::new(1).expect("positive version number"),
        AxisConfigStatus::Sealed,
        vec![],
        now,
        None,
    );

    assert_eq!(result, Err(AxisConfigError::InvalidStoredState));
}

#[test]
fn should_reject_draft_with_sealed_at() {
    let now = Utc::now();

    let result = AxisConfig::reconstitute(
        AxisConfigVersionId::new(),
        ProductTypeId::new(),
        AxisConfigVersionNo::new(1).expect("positive version number"),
        AxisConfigStatus::Draft,
        vec![],
        now,
        Some(now),
    );

    assert_eq!(result, Err(AxisConfigError::InvalidStoredState));
}

#[test]
fn should_reject_sealed_at_before_creation() {
    let now = Utc::now();

    let result = AxisConfig::reconstitute(
        AxisConfigVersionId::new(),
        ProductTypeId::new(),
        AxisConfigVersionNo::new(1).expect("positive version number"),
        AxisConfigStatus::Sealed,
        vec![],
        now,
        Some(now - Duration::seconds(1)),
    );

    assert_eq!(result, Err(AxisConfigError::InvalidStoredState));
}

#[test]
fn should_reject_duplicate_axes_in_stored_state() {
    let now = Utc::now();
    let attribute_id = AttributeId::new();

    let result = AxisConfig::reconstitute(
        AxisConfigVersionId::new(),
        ProductTypeId::new(),
        AxisConfigVersionNo::new(1).expect("positive version number"),
        AxisConfigStatus::Draft,
        vec![attribute_id, attribute_id],
        now,
        None,
    );

    assert_eq!(result, Err(AxisConfigError::InvalidStoredState));
}

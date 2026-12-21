use chrono::Utc;

use crate::features::attribute::domain::{
    attribute::Attribute,
    attribute_option::AttributeOption,
    error::AttributeError,
    value_objects::{
        AttributeCode, AttributeDataType, AttributeId, AttributeOptionCode, AttributeOptionId,
        AttributeOptionTitleEn, AttributeOptionTitleFa, AttributeStatus, AttributeTitleEn,
        AttributeTitleFa,
    },
};

fn create_option(code: &str, sort_order: i32, is_active: bool) -> AttributeOption {
    AttributeOption::reconstitute(
        AttributeOptionId::new(),
        AttributeOptionCode::new(code).unwrap(),
        AttributeOptionTitleFa::new("قرمز").unwrap(),
        AttributeOptionTitleEn::new("Red").unwrap(),
        sort_order,
        is_active,
    )
}

fn reconstitute(
    data_type: AttributeDataType,
    status: AttributeStatus,
    options: Vec<AttributeOption>,
) -> Result<Attribute, AttributeError> {
    let now = Utc::now();

    Attribute::reconstitute(
        AttributeId::new(),
        AttributeCode::new("color").unwrap(),
        AttributeTitleFa::new("رنگ").unwrap(),
        AttributeTitleEn::new("Color").unwrap(),
        None,
        data_type,
        None,
        options,
        status,
        now,
        now,
    )
}

// --------------------------------------------------
// Successful reconstitution
// --------------------------------------------------

#[test]
fn should_reconstitute_draft_attribute() {
    let attribute =
        reconstitute(AttributeDataType::Select, AttributeStatus::Draft, vec![]).unwrap();

    assert_eq!(attribute.status(), AttributeStatus::Draft);
    assert_eq!(attribute.options().len(), 0);
}

#[test]
fn should_reconstitute_active_text_attribute() {
    let attribute = reconstitute(AttributeDataType::Text, AttributeStatus::Active, vec![]).unwrap();

    assert_eq!(attribute.status(), AttributeStatus::Active);
}

#[test]
fn should_reconstitute_archived_attribute() {
    let attribute =
        reconstitute(AttributeDataType::Text, AttributeStatus::Archived, vec![]).unwrap();

    assert_eq!(attribute.status(), AttributeStatus::Archived);
}

#[test]
fn should_preserve_option_data() {
    let option_id = AttributeOptionId::new();

    let option = AttributeOption::reconstitute(
        option_id,
        AttributeOptionCode::new("red").unwrap(),
        AttributeOptionTitleFa::new("قرمز").unwrap(),
        AttributeOptionTitleEn::new("Red").unwrap(),
        1,
        true,
    );

    let attribute = reconstitute(
        AttributeDataType::Select,
        AttributeStatus::Active,
        vec![option],
    )
    .unwrap();

    let restored_option = &attribute.options()[0];

    assert_eq!(restored_option.id(), option_id);
    assert_eq!(restored_option.code().as_str(), "red");
    assert_eq!(restored_option.title_fa().as_str(), "قرمز");
    assert_eq!(restored_option.title_en().as_str(), "Red");
    assert_eq!(restored_option.sort_order(), 1);
    assert!(restored_option.is_active());
}

#[test]
fn should_preserve_inactive_options() {
    let option = create_option("red", 1, false);

    let attribute = reconstitute(
        AttributeDataType::Select,
        AttributeStatus::Draft,
        vec![option],
    )
    .unwrap();

    assert!(!attribute.options()[0].is_active());
}

#[test]
fn should_preserve_option_order() {
    let options = vec![
        create_option("red", 1, true),
        create_option("blue", 2, false),
        create_option("green", 3, true),
    ];

    let attribute =
        reconstitute(AttributeDataType::Select, AttributeStatus::Active, options).unwrap();

    assert_eq!(attribute.options()[0].code().as_str(), "red");
    assert_eq!(attribute.options()[1].code().as_str(), "blue");
    assert_eq!(attribute.options()[2].code().as_str(), "green");

    assert_eq!(attribute.options()[0].sort_order(), 1);
    assert_eq!(attribute.options()[1].sort_order(), 2);
    assert_eq!(attribute.options()[2].sort_order(), 3);
}

// --------------------------------------------------
// Invalid option collections
// --------------------------------------------------

#[test]
fn should_reject_options_for_text_attribute() {
    let result = reconstitute(
        AttributeDataType::Text,
        AttributeStatus::Draft,
        vec![create_option("red", 1, true)],
    );

    assert_eq!(result, Err(AttributeError::OptionsNotSupported));
}

#[test]
fn should_reject_duplicate_option_ids() {
    let duplicate_id = AttributeOptionId::new();

    let options = vec![
        AttributeOption::reconstitute(
            duplicate_id,
            AttributeOptionCode::new("red").unwrap(),
            AttributeOptionTitleFa::new("قرمز").unwrap(),
            AttributeOptionTitleEn::new("Red").unwrap(),
            1,
            true,
        ),
        AttributeOption::reconstitute(
            duplicate_id,
            AttributeOptionCode::new("blue").unwrap(),
            AttributeOptionTitleFa::new("آبی").unwrap(),
            AttributeOptionTitleEn::new("Blue").unwrap(),
            2,
            true,
        ),
    ];

    let result = reconstitute(AttributeDataType::Select, AttributeStatus::Draft, options);

    assert_eq!(result, Err(AttributeError::DuplicateOptionId));
}

#[test]
fn should_reject_duplicate_option_codes() {
    let options = vec![create_option("red", 1, true), create_option("red", 2, true)];

    let result = reconstitute(AttributeDataType::Select, AttributeStatus::Draft, options);

    assert_eq!(result, Err(AttributeError::DuplicateOptionCode));
}

#[test]
fn should_reject_duplicate_option_sort_orders() {
    let options = vec![
        create_option("red", 1, true),
        create_option("blue", 1, true),
    ];

    let result = reconstitute(AttributeDataType::Select, AttributeStatus::Draft, options);

    assert_eq!(result, Err(AttributeError::DuplicateOptionSortOrder));
}

#[test]
fn should_reject_non_positive_option_sort_order() {
    let options = vec![create_option("red", 0, true)];

    let result = reconstitute(AttributeDataType::Select, AttributeStatus::Draft, options);

    assert_eq!(result, Err(AttributeError::InvalidOptionSortOrder));
}

// --------------------------------------------------
// Lifecycle invariants
// --------------------------------------------------

#[test]
fn should_reject_active_select_without_active_options() {
    let options = vec![
        create_option("red", 1, false),
        create_option("blue", 2, false),
    ];

    let result = reconstitute(AttributeDataType::Select, AttributeStatus::Active, options);

    assert_eq!(result, Err(AttributeError::NoActiveOptions));
}

#[test]
fn should_reject_active_multiselect_without_active_options() {
    let result = reconstitute(
        AttributeDataType::MultiSelect,
        AttributeStatus::Active,
        vec![],
    );

    assert_eq!(result, Err(AttributeError::NoActiveOptions));
}

#[test]
fn should_allow_draft_select_without_options() {
    let attribute =
        reconstitute(AttributeDataType::Select, AttributeStatus::Draft, vec![]).unwrap();

    assert_eq!(attribute.status(), AttributeStatus::Draft);
    assert!(attribute.options().is_empty());
}

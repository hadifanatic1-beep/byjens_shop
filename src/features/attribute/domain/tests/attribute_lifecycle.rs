use chrono::Utc;

use crate::features::attribute::domain::{
    attribute::Attribute,
    error::AttributeError,
    value_objects::{
        AttributeCode, AttributeDataType, AttributeId, AttributeOptionCode, AttributeOptionId,
        AttributeOptionTitleEn, AttributeOptionTitleFa, AttributeStatus, AttributeTitleEn,
        AttributeTitleFa, AttributeUnit,
    },
};

fn create_attribute(data_type: AttributeDataType) -> Attribute {
    Attribute::create(
        AttributeId::new(),
        AttributeCode::new("color").unwrap(),
        AttributeTitleFa::new("رنگ").unwrap(),
        AttributeTitleEn::new("Color").unwrap(),
        None,
        data_type,
        None,
        Utc::now(),
    )
    .unwrap()
}

fn add_option(attribute: &mut Attribute, code: &str) -> AttributeOptionId {
    let id = AttributeOptionId::new();

    attribute
        .add_option(
            id,
            AttributeOptionCode::new(code).unwrap(),
            AttributeOptionTitleFa::new("قرمز").unwrap(),
            AttributeOptionTitleEn::new("Red").unwrap(),
            Utc::now(),
        )
        .unwrap();

    id
}

// --------------------------------------------------
// Draft
// --------------------------------------------------

#[test]
fn should_create_attribute_as_draft() {
    let attribute = create_attribute(AttributeDataType::Select);

    assert_eq!(attribute.status(), AttributeStatus::Draft);
}

#[test]
fn should_allow_activating_text_attribute_without_options() {
    let mut attribute = create_attribute(AttributeDataType::Text);

    let result = attribute.activate(Utc::now());

    assert!(result.is_ok());
    assert_eq!(attribute.status(), AttributeStatus::Active);
}

#[test]
fn should_allow_activating_number_attribute_without_options() {
    let mut attribute = create_attribute(AttributeDataType::Number);

    attribute.activate(Utc::now()).unwrap();

    assert_eq!(attribute.status(), AttributeStatus::Active);
}

#[test]
fn should_allow_activating_boolean_attribute_without_options() {
    let mut attribute = create_attribute(AttributeDataType::Boolean);

    attribute.activate(Utc::now()).unwrap();

    assert_eq!(attribute.status(), AttributeStatus::Active);
}

#[test]
fn should_reject_activating_select_attribute_without_active_options() {
    let mut attribute = create_attribute(AttributeDataType::Select);

    let result = attribute.activate(Utc::now());

    assert_eq!(result, Err(AttributeError::NoActiveOptions));
    assert_eq!(attribute.status(), AttributeStatus::Draft);
}

#[test]
fn should_reject_activating_multiselect_attribute_without_active_options() {
    let mut attribute = create_attribute(AttributeDataType::MultiSelect);

    let result = attribute.activate(Utc::now());

    assert_eq!(result, Err(AttributeError::NoActiveOptions));
    assert_eq!(attribute.status(), AttributeStatus::Draft);
}

#[test]
fn should_activate_select_attribute_with_active_option() {
    let mut attribute = create_attribute(AttributeDataType::Select);

    add_option(&mut attribute, "red");

    attribute.activate(Utc::now()).unwrap();

    assert_eq!(attribute.status(), AttributeStatus::Active);
}

// --------------------------------------------------
// Structural changes
// --------------------------------------------------

#[test]
fn should_reject_changing_unit_after_activation() {
    let mut attribute = Attribute::create(
        AttributeId::new(),
        AttributeCode::new("weight").unwrap(),
        AttributeTitleFa::new("وزن").unwrap(),
        AttributeTitleEn::new("Weight").unwrap(),
        None,
        AttributeDataType::Number,
        None,
        Utc::now(),
    )
    .unwrap();

    attribute.activate(Utc::now()).unwrap();

    let result = attribute.change_unit(Some(AttributeUnit::new("kg").unwrap()), Utc::now());

    assert_eq!(result, Err(AttributeError::NotDraft));
}

// --------------------------------------------------
// Active option invariants
// --------------------------------------------------

#[test]
fn should_reject_deactivating_last_active_option_of_active_attribute() {
    let mut attribute = create_attribute(AttributeDataType::Select);

    let option_id = add_option(&mut attribute, "red");

    attribute.activate(Utc::now()).unwrap();

    let result = attribute.deactivate_option(option_id, Utc::now());

    assert_eq!(result, Err(AttributeError::NoActiveOptions));

    assert!(attribute.options()[0].is_active());
    assert_eq!(attribute.status(), AttributeStatus::Active);
}

#[test]
fn should_allow_deactivating_option_when_another_active_option_exists() {
    let mut attribute = create_attribute(AttributeDataType::Select);

    let red_id = add_option(&mut attribute, "red");
    add_option(&mut attribute, "blue");

    attribute.activate(Utc::now()).unwrap();

    attribute.deactivate_option(red_id, Utc::now()).unwrap();

    assert!(!attribute.options()[0].is_active());
    assert!(attribute.options()[1].is_active());
}

#[test]
fn should_allow_adding_option_to_active_attribute() {
    let mut attribute = create_attribute(AttributeDataType::Select);

    add_option(&mut attribute, "red");

    attribute.activate(Utc::now()).unwrap();

    add_option(&mut attribute, "blue");

    assert_eq!(attribute.options().len(), 2);
    assert!(attribute.options()[1].is_active());
    assert_eq!(attribute.status(), AttributeStatus::Active);
}

// --------------------------------------------------
// Active attribute metadata
// --------------------------------------------------

#[test]
fn should_allow_updating_titles_after_activation() {
    let mut attribute = create_attribute(AttributeDataType::Text);

    attribute.activate(Utc::now()).unwrap();

    attribute
        .update_titles(
            AttributeTitleFa::new("رنگ محصول").unwrap(),
            AttributeTitleEn::new("Product Color").unwrap(),
            Utc::now(),
        )
        .unwrap();

    assert_eq!(attribute.title_fa().as_str(), "رنگ محصول");
    assert_eq!(attribute.title_en().as_str(), "Product Color");
}

#[test]
fn should_allow_updating_description_after_activation() {
    let mut attribute = create_attribute(AttributeDataType::Text);

    attribute.activate(Utc::now()).unwrap();

    attribute
        .update_description(Some("توضیحات ویژگی رنگ".to_owned()), Utc::now())
        .unwrap();

    assert_eq!(attribute.description(), Some("توضیحات ویژگی رنگ"));
}

// --------------------------------------------------
// Archive
// --------------------------------------------------

#[test]
fn should_archive_active_attribute() {
    let mut attribute = create_attribute(AttributeDataType::Text);

    attribute.activate(Utc::now()).unwrap();
    attribute.archive(Utc::now()).unwrap();

    assert_eq!(attribute.status(), AttributeStatus::Archived);
}

#[test]
fn should_archive_draft_attribute() {
    let mut attribute = create_attribute(AttributeDataType::Text);

    attribute.archive(Utc::now()).unwrap();

    assert_eq!(attribute.status(), AttributeStatus::Archived);
}

#[test]
fn should_reject_activating_archived_attribute() {
    let mut attribute = create_attribute(AttributeDataType::Text);

    attribute.archive(Utc::now()).unwrap();

    let result = attribute.activate(Utc::now());

    assert_eq!(result, Err(AttributeError::Archived));
}

#[test]
fn should_reject_updating_archived_attribute() {
    let mut attribute = create_attribute(AttributeDataType::Text);

    attribute.archive(Utc::now()).unwrap();

    let result = attribute.update_titles(
        AttributeTitleFa::new("رنگ محصول").unwrap(),
        AttributeTitleEn::new("Product Color").unwrap(),
        Utc::now(),
    );

    assert_eq!(result, Err(AttributeError::Archived));
}

#[test]
fn should_reject_adding_option_to_archived_attribute() {
    let mut attribute = create_attribute(AttributeDataType::Select);

    attribute.archive(Utc::now()).unwrap();

    let result = attribute.add_option(
        AttributeOptionId::new(),
        AttributeOptionCode::new("red").unwrap(),
        AttributeOptionTitleFa::new("قرمز").unwrap(),
        AttributeOptionTitleEn::new("Red").unwrap(),
        Utc::now(),
    );

    assert_eq!(result, Err(AttributeError::Archived));
}

#[test]
fn should_reject_archiving_already_archived_attribute() {
    let mut attribute = create_attribute(AttributeDataType::Text);

    attribute.archive(Utc::now()).unwrap();

    let result = attribute.archive(Utc::now());

    assert_eq!(result, Err(AttributeError::Archived));
}

// --------------------------------------------------
// Details
// --------------------------------------------------

#[test]
fn should_clear_description_when_update_asks_for_clear() {
    let mut attribute = create_attribute(AttributeDataType::Text);

    attribute
        .update_description(Some("توضیحات".to_owned()), Utc::now())
        .unwrap();

    attribute
        .update_details(None, None, Some(None), Utc::now())
        .unwrap();

    assert_eq!(attribute.description(), None);
}

#[test]
fn should_leave_description_unchanged_when_update_does_not_mention_it() {
    let mut attribute = create_attribute(AttributeDataType::Text);

    attribute
        .update_description(Some("توضیحات".to_owned()), Utc::now())
        .unwrap();

    attribute
        .update_details(None, None, None, Utc::now())
        .unwrap();

    assert_eq!(attribute.description(), Some("توضیحات"));
}

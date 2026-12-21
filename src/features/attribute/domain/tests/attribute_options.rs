use chrono::Utc;

use crate::features::attribute::domain::{
    attribute::Attribute,
    error::AttributeError,
    value_objects::{
        AttributeCode, AttributeDataType, AttributeId, AttributeOptionCode, AttributeOptionId,
        AttributeOptionTitleEn, AttributeOptionTitleFa, AttributeTitleEn, AttributeTitleFa,
    },
};

fn create_select_attribute() -> Attribute {
    Attribute::create(
        AttributeId::new(),
        AttributeCode::new("color").unwrap(),
        AttributeTitleFa::new("رنگ").unwrap(),
        AttributeTitleEn::new("Color").unwrap(),
        None,
        AttributeDataType::Select,
        None,
        Utc::now(),
    )
    .unwrap()
}

fn add_option(
    attribute: &mut Attribute,
    code: &str,
    title_fa: &str,
    title_en: &str,
) -> Result<AttributeOptionId, AttributeError> {
    let id = AttributeOptionId::new();

    attribute.add_option(
        id,
        AttributeOptionCode::new(code)?,
        AttributeOptionTitleFa::new(title_fa)?,
        AttributeOptionTitleEn::new(title_en)?,
        Utc::now(),
    )?;

    Ok(id)
}

// --------------------------------------------------
// Add option
// --------------------------------------------------

#[test]
fn should_add_option_to_select_attribute() {
    let mut attribute = create_select_attribute();

    let result = add_option(&mut attribute, "red", "قرمز", "Red");

    assert!(result.is_ok());
    assert_eq!(attribute.options().len(), 1);

    let option = &attribute.options()[0];

    assert_eq!(option.code().as_str(), "red");
    assert_eq!(option.title_fa().as_str(), "قرمز");
    assert_eq!(option.title_en().as_str(), "Red");
    assert_eq!(option.sort_order(), 1);
    assert!(option.is_active());
}

#[test]
fn should_assign_incremental_sort_order_to_options() {
    let mut attribute = create_select_attribute();

    add_option(&mut attribute, "red", "قرمز", "Red").unwrap();
    add_option(&mut attribute, "blue", "آبی", "Blue").unwrap();
    add_option(&mut attribute, "green", "سبز", "Green").unwrap();

    let options = attribute.options();

    assert_eq!(options[0].sort_order(), 1);
    assert_eq!(options[1].sort_order(), 2);
    assert_eq!(options[2].sort_order(), 3);
}

#[test]
fn should_reject_options_for_text_attribute() {
    let mut attribute = Attribute::create(
        AttributeId::new(),
        AttributeCode::new("material").unwrap(),
        AttributeTitleFa::new("جنس").unwrap(),
        AttributeTitleEn::new("Material").unwrap(),
        None,
        AttributeDataType::Text,
        None,
        Utc::now(),
    )
    .unwrap();

    let result = add_option(&mut attribute, "wood", "چوب", "Wood");

    assert_eq!(result, Err(AttributeError::OptionsNotSupported));
}

// --------------------------------------------------
// Duplicate validation
// --------------------------------------------------

#[test]
fn should_reject_duplicate_option_id() {
    let mut attribute = create_select_attribute();

    let id = AttributeOptionId::new();

    attribute
        .add_option(
            id,
            AttributeOptionCode::new("red").unwrap(),
            AttributeOptionTitleFa::new("قرمز").unwrap(),
            AttributeOptionTitleEn::new("Red").unwrap(),
            Utc::now(),
        )
        .unwrap();

    let result = attribute.add_option(
        id,
        AttributeOptionCode::new("blue").unwrap(),
        AttributeOptionTitleFa::new("آبی").unwrap(),
        AttributeOptionTitleEn::new("Blue").unwrap(),
        Utc::now(),
    );

    assert_eq!(result, Err(AttributeError::DuplicateOptionId));
}

#[test]
fn should_reject_duplicate_option_code() {
    let mut attribute = create_select_attribute();

    add_option(&mut attribute, "red", "قرمز", "Red").unwrap();

    let result = add_option(&mut attribute, "red", "قرمز تیره", "Dark Red");

    assert_eq!(result, Err(AttributeError::DuplicateOptionCode));
}

// --------------------------------------------------
// Update option
// --------------------------------------------------

#[test]
fn should_update_option_titles() {
    let mut attribute = create_select_attribute();

    let option_id = add_option(&mut attribute, "red", "قرمز", "Red").unwrap();

    attribute
        .update_option(
            option_id,
            Some(AttributeOptionTitleFa::new("قرمز روشن").unwrap()),
            Some(AttributeOptionTitleEn::new("Light Red").unwrap()),
            Utc::now(),
        )
        .unwrap();

    let option = &attribute.options()[0];

    assert_eq!(option.title_fa().as_str(), "قرمز روشن");
    assert_eq!(option.title_en().as_str(), "Light Red");

    // Option code must remain unchanged.
    assert_eq!(option.code().as_str(), "red");
}

#[test]
fn should_return_error_when_updating_non_existing_option() {
    let mut attribute = create_select_attribute();

    let result = attribute.update_option(
        AttributeOptionId::new(),
        Some(AttributeOptionTitleFa::new("قرمز").unwrap()),
        Some(AttributeOptionTitleEn::new("Red").unwrap()),
        Utc::now(),
    );

    assert_eq!(result, Err(AttributeError::OptionNotFound));
}

// --------------------------------------------------
// Activate / Deactivate option
// --------------------------------------------------

#[test]
fn should_deactivate_active_option() {
    let mut attribute = create_select_attribute();

    let option_id = add_option(&mut attribute, "red", "قرمز", "Red").unwrap();

    attribute.deactivate_option(option_id, Utc::now()).unwrap();

    assert!(!attribute.options()[0].is_active());
}

#[test]
fn should_activate_inactive_option() {
    let mut attribute = create_select_attribute();

    let option_id = add_option(&mut attribute, "red", "قرمز", "Red").unwrap();

    attribute.deactivate_option(option_id, Utc::now()).unwrap();

    attribute.activate_option(option_id, Utc::now()).unwrap();

    assert!(attribute.options()[0].is_active());
}

#[test]
fn should_reject_activating_already_active_option() {
    let mut attribute = create_select_attribute();

    let option_id = add_option(&mut attribute, "red", "قرمز", "Red").unwrap();

    let result = attribute.activate_option(option_id, Utc::now());

    assert_eq!(result, Err(AttributeError::OptionAlreadyActive));
}

#[test]
fn should_reject_deactivating_already_inactive_option() {
    let mut attribute = create_select_attribute();

    let option_id = add_option(&mut attribute, "red", "قرمز", "Red").unwrap();

    attribute.deactivate_option(option_id, Utc::now()).unwrap();

    let result = attribute.deactivate_option(option_id, Utc::now());

    assert_eq!(result, Err(AttributeError::OptionAlreadyInactive));
}

// --------------------------------------------------
// Reorder options
// --------------------------------------------------

#[test]
fn should_reorder_options() {
    let mut attribute = create_select_attribute();

    let red_id = add_option(&mut attribute, "red", "قرمز", "Red").unwrap();
    let blue_id = add_option(&mut attribute, "blue", "آبی", "Blue").unwrap();
    let green_id = add_option(&mut attribute, "green", "سبز", "Green").unwrap();

    attribute.reorder_options(green_id, 1, Utc::now()).unwrap();

    let options = attribute.options();

    assert_eq!(options[0].id(), green_id);
    assert_eq!(options[1].id(), red_id);
    assert_eq!(options[2].id(), blue_id);

    assert_eq!(options[0].sort_order(), 1);
    assert_eq!(options[1].sort_order(), 2);
    assert_eq!(options[2].sort_order(), 3);
}

#[test]
fn should_reject_invalid_reorder_position() {
    let mut attribute = create_select_attribute();

    let option_id = add_option(&mut attribute, "red", "قرمز", "Red").unwrap();

    let result = attribute.reorder_options(option_id, 2, Utc::now());

    assert_eq!(result, Err(AttributeError::InvalidSortPosition));
}

#[test]
fn should_return_error_when_reordering_non_existing_option() {
    let mut attribute = create_select_attribute();

    let result = attribute.reorder_options(AttributeOptionId::new(), 1, Utc::now());

    assert_eq!(result, Err(AttributeError::OptionNotFound));
}

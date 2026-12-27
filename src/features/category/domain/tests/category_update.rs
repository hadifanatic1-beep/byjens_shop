use super::helpers::create_category;
use crate::features::category::domain::{CategoryError, CategoryUpdate};

#[test]
fn should_change_individual_fields() {
    let mut category = create_category();

    category.change_title_fa("موبایل").unwrap();
    category.change_title_en("Mobile Phones").unwrap();
    category.change_slug("mobile-phones").unwrap();
    category.change_description(None).unwrap();
    category.change_sort(2);

    assert_eq!(category.title_fa().as_str(), "موبایل");
    assert_eq!(category.title_en().as_str(), "Mobile Phones");
    assert_eq!(category.slug().as_str(), "mobile-phones");
    assert_eq!(category.description(), None);
    assert_eq!(category.sort().value(), 2);
}

#[test]
fn should_update_only_provided_fields() {
    let mut category = create_category();

    category
        .update(CategoryUpdate {
            title_fa: Some("موبایل".to_string()),
            title_en: None,
            slug: Some("mobile-phones".to_string()),
            description: None,
            sort: Some(2),
            product_type_id: None,
        })
        .unwrap();

    assert_eq!(category.title_fa().as_str(), "موبایل");
    assert_eq!(category.title_en().as_str(), "Electronics");
    assert_eq!(category.slug().as_str(), "mobile-phones");
    assert_eq!(category.description(), Some("Electronic products"));
    assert_eq!(category.sort().value(), 2);
}

#[test]
fn should_clear_description_during_update() {
    let mut category = create_category();

    category
        .update(CategoryUpdate {
            description: Some(None),
            ..Default::default()
        })
        .unwrap();

    assert_eq!(category.description(), None);
}

#[test]
fn should_set_description_during_update() {
    let mut category = create_category();

    category
        .update(CategoryUpdate {
            description: Some(Some("Mobile devices".to_string())),
            ..Default::default()
        })
        .unwrap();

    assert_eq!(category.description(), Some("Mobile devices"));
}

#[test]
fn should_not_change_any_field_if_update_validation_fails() {
    let mut category = create_category();

    let result = category.update(CategoryUpdate {
        title_fa: Some("موبایل".to_string()),
        slug: Some("INVALID SLUG".to_string()),
        description: Some(None),
        sort: Some(2),
        ..Default::default()
    });

    assert!(matches!(result, Err(CategoryError::Slug(_))));

    assert_eq!(category.title_fa().as_str(), "الکترونیک");
    assert_eq!(category.slug().as_str(), "electronics");
    assert_eq!(category.description(), Some("Electronic products"));
    assert_eq!(category.sort().value(), 1);
}

#[test]
fn should_reject_invalid_title_during_update() {
    let mut category = create_category();

    let result = category.update(CategoryUpdate {
        title_fa: Some("   ".to_string()),
        ..Default::default()
    });

    assert!(matches!(result, Err(CategoryError::TitleFa(_))));
    assert_eq!(category.title_fa().as_str(), "الکترونیک");
}

#[test]
fn should_trim_description_and_clear_blank_description() {
    let mut category = create_category();

    category
        .change_description(Some("  Mobile devices  ".to_string()))
        .unwrap();
    assert_eq!(category.description(), Some("Mobile devices"));

    category
        .change_description(Some("   ".to_string()))
        .unwrap();
    assert_eq!(category.description(), None);
}

#[test]
fn should_reject_too_long_description_and_keep_previous_one() {
    let mut category = create_category();

    let result = category.change_description(Some("a".repeat(2001)));

    assert!(matches!(
        result,
        Err(CategoryError::DescriptionTooLong { .. })
    ));
    assert_eq!(category.description(), Some("Electronic products"));
}

use super::helpers::{create_category, create_category_with_parent};
use crate::features::category::domain::Category;

#[test]
fn should_create_valid_category() {
    let category = create_category();

    assert_eq!(category.title_fa().as_str(), "الکترونیک");
    assert_eq!(category.title_en().as_str(), "Electronics");
    assert_eq!(category.slug().as_str(), "electronics");
    assert_eq!(category.description(), Some("Electronic products"));
    assert_eq!(category.sort().value(), 1);
    assert_eq!(category.parent_id(), None);
}

#[test]
fn should_create_child_category() {
    let parent_id = Category::create("الکترونیک", "Electronics", "electronics", None, 1, None)
        .unwrap()
        .id();

    let category = create_category_with_parent(Some(parent_id));

    assert_eq!(category.parent_id(), Some(parent_id));
}

#[test]
fn should_pre_build_valid_category() {
    let category =
        Category::pre_build("الکترونیک", "Electronics", "electronics", None, None).unwrap();

    assert_eq!(category.title_fa().as_str(), "الکترونیک");
    assert_eq!(category.title_en().as_str(), "Electronics");
    assert_eq!(category.slug().as_str(), "electronics");
    assert_eq!(category.parent_id(), None);
}

#[test]
fn should_build_category_with_sort() {
    let category = Category::pre_build("الکترونیک", "Electronics", "electronics", None, None)
        .unwrap()
        .build(5);

    assert_eq!(category.sort().value(), 5);
}

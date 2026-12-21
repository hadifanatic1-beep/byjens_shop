use super::helpers::{create_category, create_category_with_parent};
use crate::features::category::domain::{CategoryError, CategoryId};

#[test]
fn should_reject_self_parenting_without_changing_parent() {
    let mut category = create_category();
    let id = category.id();

    let result = category.change_parent(Some(id));

    assert!(matches!(result, Err(CategoryError::SelfParenting)));
    assert_eq!(category.parent_id(), None);
}

#[test]
fn should_change_parent() {
    let mut category = create_category();
    let new_parent_id = CategoryId::new();

    category.change_parent(Some(new_parent_id)).unwrap();

    assert_eq!(category.parent_id(), Some(new_parent_id));
}

#[test]
fn should_remove_parent() {
    let parent_id = CategoryId::new();

    let mut category = create_category_with_parent(Some(parent_id));

    category.change_parent(None).unwrap();

    assert_eq!(category.parent_id(), None);
}

use super::helpers::reconstitute_category;
use crate::features::category::domain::{CategoryError, CategoryId};

#[test]
fn should_reconstitute_category() {
    let id = CategoryId::new();
    let parent_id = Some(CategoryId::new());

    let category =
        reconstitute_category(id, "الکترونیک", "Electronics", "electronics", 1, parent_id).unwrap();

    assert_eq!(category.id(), id);
    assert_eq!(category.parent_id(), parent_id);
    assert_eq!(category.slug().as_str(), "electronics");
}

#[test]
fn should_reject_self_parenting_during_reconstitution() {
    let id = CategoryId::new();

    let result = reconstitute_category(id, "الکترونیک", "Electronics", "electronics", 1, Some(id));

    assert!(matches!(result, Err(CategoryError::SelfParenting)));
}

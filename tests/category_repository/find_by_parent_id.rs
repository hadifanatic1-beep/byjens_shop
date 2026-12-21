use byjens_shop::features::category::{
    application::ports::CategoryRepository, infrastructure::PostgresCategoryRepository,
};

use crate::common::{database, fixtures::CategoryFixtures};

#[tokio::test]
async fn should_find_categories_by_same_parent_id() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let repository = PostgresCategoryRepository::new(pool);

    let mut fixtures = CategoryFixtures::new(&repository);

    let parent = fixtures
        .create_category(None)
        .await
        .expect("Failed to create parent category");

    let first_child = fixtures
        .create_category(Some(parent.id()))
        .await
        .expect("Failed to create first child category");

    let second_child = fixtures
        .create_category(Some(parent.id()))
        .await
        .expect("Failed to create second child category");

    let existing_categories = repository
        .find_by_parent_id(Some(parent.id()))
        .await
        .expect("Failed to find categories by parent id");

    assert_eq!(existing_categories.len(), 2);

    assert!(
        existing_categories
            .iter()
            .all(|category| category.parent_id() == Some(parent.id()))
    );

    let found_ids: Vec<_> = existing_categories
        .iter()
        .map(|category| category.id())
        .collect();

    assert!(found_ids.contains(&first_child.id()));
    assert!(found_ids.contains(&second_child.id()));

    fixtures
        .cleanup()
        .await
        .expect("Failed to cleanup test categories");
}

#[tokio::test]
async fn should_find_root_categories_when_parent_id_is_none() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let repository = PostgresCategoryRepository::new(pool);

    let mut fixtures = CategoryFixtures::new(&repository);

    let parent_one = fixtures
        .create_category(None)
        .await
        .expect("Failed to create parent category one");

    let parent_two = fixtures
        .create_category(None)
        .await
        .expect("Failed to create parent category two");

    let first_child = fixtures
        .create_category(Some(parent_one.id()))
        .await
        .expect("Failed to create first child category");

    let existing_categories = repository
        .find_by_parent_id(None)
        .await
        .expect("Failed to find root categories by none parent id");

    assert_eq!(existing_categories.len(), 2);

    let found_ids: Vec<_> = existing_categories
        .iter()
        .map(|category| category.id())
        .collect();

    assert!(found_ids.contains(&parent_one.id()));
    assert!(found_ids.contains(&parent_two.id()));
    assert!(found_ids.iter().all(|id| *id != first_child.id()));

    assert!(
        existing_categories
            .iter()
            .all(|category| category.parent_id().is_none())
    );

    fixtures
        .cleanup()
        .await
        .expect("Failed to cleanup test categories");
}

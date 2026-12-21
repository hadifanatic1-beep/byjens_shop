use byjens_shop::features::category::{
    application::ports::CategoryRepository, infrastructure::persistence::PostgresCategoryRepository,
};

use crate::common::{database, fixtures::CategoryFixtures};

#[tokio::test]
async fn should_create_root_category() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let repository = PostgresCategoryRepository::new(pool);

    let mut fixtures = CategoryFixtures::new(&repository);

    let category = fixtures
        .create_category(None)
        .await
        .expect("Failed to create category");

    let persisted_category = repository
        .find_by_id(category.id())
        .await
        .expect("Failed to find category")
        .expect("Category should exist in database");

    assert_eq!(persisted_category.id(), category.id());
    assert_eq!(persisted_category.parent_id(), None);

    fixtures
        .cleanup()
        .await
        .expect("Failed to cleanup test categories");
}

#[tokio::test]
async fn should_create_child_category() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let repository = PostgresCategoryRepository::new(pool);
    let mut fixtures = CategoryFixtures::new(&repository);

    let parent = fixtures
        .create_category(None)
        .await
        .expect("Failed to create parent category");

    let persisted_parent = repository
        .find_by_id(parent.id())
        .await
        .expect("Failed to find parent category")
        .expect("Parent category should exist in database");

    let child = fixtures
        .create_category(Some(persisted_parent.id()))
        .await
        .expect("Failed to create child category");

    let persisted_child = repository
        .find_by_id(child.id())
        .await
        .expect("Failed to find child category")
        .expect("Child category should exist in database");

    assert_eq!(persisted_parent.id(), parent.id());
    assert_eq!(persisted_child.id(), child.id());
    assert_eq!(persisted_child.parent_id(), Some(persisted_parent.id()));

    fixtures
        .cleanup()
        .await
        .expect("Failed to cleanup test categories");
}

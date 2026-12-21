use byjens_shop::features::category::{
    application::{CategoryRepositoryError, ports::CategoryRepository},
    domain::CategoryId,
    infrastructure::PostgresCategoryRepository,
};

use crate::common::{database, fixtures::CategoryFixtures};

#[tokio::test]
async fn should_delete_existing_category() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let repository = PostgresCategoryRepository::new(pool);
    let mut fixtures = CategoryFixtures::new(&repository);

    let category = fixtures
        .create_category(None)
        .await
        .expect("Failed to create category");

    let category_id = category.id();

    // Act: Delete category.
    repository
        .delete(category_id)
        .await
        .expect("Failed to delete category");

    let result = repository
        .find_by_id(category_id)
        .await
        .expect("Failed to find category");

    assert!(result.is_none(), "Category should not exist after deletion");

    fixtures
        .cleanup()
        .await
        .expect("Failed to cleanup test categories");
}

#[tokio::test]
async fn should_return_not_found_when_deleting_nonexistent_category() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");
    let repository = PostgresCategoryRepository::new(pool);

    let category_id = CategoryId::new();

    let result = repository.delete(category_id).await;

    assert!(matches!(result, Err(CategoryRepositoryError::NotFound)));
}

#[tokio::test]
async fn should_return_has_children_when_deleting_parent_category() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let repository = PostgresCategoryRepository::new(pool);

    let mut fixtures = CategoryFixtures::new(&repository);

    let parent = fixtures
        .create_category(None)
        .await
        .expect("Failed to create parent category");

    let _child = fixtures
        .create_category(Some(parent.id()))
        .await
        .expect("Failed to create child category");

    let result = repository.delete(parent.id()).await;

    assert!(matches!(result, Err(CategoryRepositoryError::HasChildren)));

    fixtures
        .cleanup()
        .await
        .expect("Failed to cleanup test categories")
}

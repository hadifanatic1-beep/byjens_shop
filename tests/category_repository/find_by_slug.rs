use byjens_shop::features::category::{
    application::ports::CategoryRepository,
    domain::CategorySlug,
    infrastructure::PostgresCategoryRepository,
};

use crate::common::{database, fixtures::CategoryFixtures};

#[tokio::test]
async fn should_find_category_by_slug() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let repository = PostgresCategoryRepository::new(pool);

    let mut fixtures = CategoryFixtures::new(&repository);

    let category = fixtures
        .create_category(None)
        .await
        .expect("Failed to create category");

    let result = repository
        .find_by_slug(category.slug())
        .await
        .expect("Failed to find category");

    let found_category = result.expect("Category should exist");

    assert_eq!(found_category.id(), category.id());
    assert_eq!(found_category.slug(), category.slug());
    assert_eq!(found_category.title_en(), category.title_en());
    assert_eq!(found_category.title_fa(), category.title_fa());

    fixtures
        .cleanup()
        .await
        .expect("Failed to cleanup test categories");
}

#[tokio::test]
async fn should_return_none_when_category_slug_does_not_exist() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let repository = PostgresCategoryRepository::new(pool);

    let result = repository
        .find_by_slug(&CategorySlug::new("non-existent-category").expect("Invalid slug"))
        .await
        .expect("Find operation should succeed");

    assert!(result.is_none());
}

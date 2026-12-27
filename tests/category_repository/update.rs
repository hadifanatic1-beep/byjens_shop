use byjens_shop::features::category::{
    application::{CategoryRepositoryError, ports::CategoryRepository},
    domain::{
        Category, CategoryId,
        value_objects::{CategorySlug, CategoryTitleEn, CategoryTitleFa},
    },
    infrastructure::persistence::PostgresCategoryRepository,
};

use crate::common::{database, fixtures::CategoryFixtures};

fn updated_category(
    category: &Category,
    title_fa: &str,
    title_en: &str,
    slug: &str,
    description: Option<&str>,
    parent_id: Option<CategoryId>,
) -> Category {
    Category::reconstitute(
        category.id(),
        CategoryTitleFa::new(title_fa).expect("Invalid Persian title"),
        CategoryTitleEn::new(title_en).expect("Invalid English title"),
        CategorySlug::new(slug).expect("Invalid slug"),
        description.map(str::to_owned),
        category.sort(),
        parent_id,
        None,
        category.created_at(),
        category.updated_at(),
    )
    .expect("Failed to reconstitute updated category")
}

#[tokio::test]
async fn should_update_category_details() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let repository = PostgresCategoryRepository::new(pool);
    let mut fixtures = CategoryFixtures::new(&repository);

    let category = fixtures
        .create_category(None)
        .await
        .expect("Failed to create category");

    let updated = updated_category(
        &category,
        "دسته‌بندی به‌روز",
        "Updated Category",
        "updated-category",
        Some("Updated description"),
        category.parent_id(),
    );

    let result = repository
        .update(updated)
        .await
        .expect("Failed to update category details");

    assert_eq!(result.id(), category.id());
    assert_eq!(result.title_fa().as_str(), "دسته‌بندی به‌روز");
    assert_eq!(result.title_en().as_str(), "Updated Category");
    assert_eq!(result.slug().as_str(), "updated-category");
    assert_eq!(result.description(), Some("Updated description"));
    assert_eq!(result.parent_id(), category.parent_id());

    fixtures
        .cleanup()
        .await
        .expect("Failed to cleanup test categories");
}

#[tokio::test]
async fn should_not_change_parent_id_when_updating_category_details() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let repository = PostgresCategoryRepository::new(pool);
    let mut fixtures = CategoryFixtures::new(&repository);

    let original_parent = fixtures
        .create_category(None)
        .await
        .expect("Failed to create original parent");

    let another_parent = fixtures
        .create_category(None)
        .await
        .expect("Failed to create another parent");

    let category = fixtures
        .create_category(Some(original_parent.id()))
        .await
        .expect("Failed to create child category");

    let updated = updated_category(
        &category,
        "دسته فرزند به‌روز",
        "Updated Child",
        "updated-child",
        Some("Updated child description"),
        Some(another_parent.id()),
    );

    let result = repository
        .update(updated)
        .await
        .expect("Failed to update category details");

    assert_eq!(result.title_en().as_str(), "Updated Child");
    assert_eq!(result.parent_id(), Some(original_parent.id()));

    let persisted_category = repository
        .find_by_id(category.id())
        .await
        .expect("Failed to find updated category")
        .expect("Updated category was not found");

    assert_eq!(persisted_category.parent_id(), Some(original_parent.id()));

    fixtures
        .cleanup()
        .await
        .expect("Failed to cleanup test categories");
}

#[tokio::test]
async fn should_return_duplicate_when_updated_slug_already_exists() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let repository = PostgresCategoryRepository::new(pool);
    let mut fixtures = CategoryFixtures::new(&repository);

    let first_category = fixtures
        .create_category(None)
        .await
        .expect("Failed to create first category");

    let second_category = fixtures
        .create_category(None)
        .await
        .expect("Failed to create second category");

    // Reload so the aggregate carries the currently stored `updated_at`:
    // creating the second root may have renumbered sorts (and bumped
    // `updated_at`) in the meantime, which must surface as a conflict only
    // when the caller actually holds a stale copy.
    let first_category = repository
        .find_by_id(first_category.id())
        .await
        .expect("Failed to reload first category")
        .expect("First category was not found");

    let updated = updated_category(
        &first_category,
        first_category.title_fa().as_str(),
        first_category.title_en().as_str(),
        second_category.slug().as_str(),
        Some("Updated description"),
        first_category.parent_id(),
    );

    let result = repository.update(updated).await;

    assert!(matches!(result, Err(CategoryRepositoryError::Duplicate)));

    fixtures
        .cleanup()
        .await
        .expect("Failed to cleanup test categories");
}

#[tokio::test]
async fn should_return_not_found_when_category_does_not_exist() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let repository = PostgresCategoryRepository::new(pool);

    let category = Category::reconstitute(
        CategoryId::new(),
        CategoryTitleFa::new("دسته ناموجود").expect("Invalid Persian title"),
        CategoryTitleEn::new("Non-existent Category").expect("Invalid English title"),
        CategorySlug::new("non-existent-category").expect("Invalid slug"),
        None,
        byjens_shop::features::category::domain::CategorySort::new(1),
        None,
        None,
        chrono::Utc::now(),
        chrono::Utc::now(),
    )
    .expect("Failed to reconstitute category");

    let result = repository.update(category).await;

    assert!(matches!(result, Err(CategoryRepositoryError::NotFound)));
}

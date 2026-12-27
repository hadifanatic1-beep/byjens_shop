use uuid::Uuid;

use byjens_shop::{
    features::{
        attribute::infrastructure::persistence::PostgresAttributeRepository,
        category::{
            application::ports::{
                CategoryFilterEntry, CategoryFilterRepository, CategoryFilterRepositoryError,
                CategoryRepository,
            },
            domain::{Category, CategoryId},
            infrastructure::persistence::{
                PostgresCategoryFilterRepository, PostgresCategoryRepository,
            },
        },
        product_type::{
            application::ports::ProductTypeRepository,
            infrastructure::persistence::PostgresProductTypeRepository,
        },
    },
    shared::kernel::ProductTypeId,
};
use std::sync::Arc;

use crate::common::{
    database,
    fixtures::{AttributeFixtures, ProductTypeFixtures, product_variant_guard},
};

fn entry(
    attribute_id: byjens_shop::shared::kernel::AttributeId,
    sort_order: i32,
) -> CategoryFilterEntry {
    CategoryFilterEntry {
        attribute_id,
        sort_order,
    }
}

async fn create_category(
    repository: &PostgresCategoryRepository,
    product_type_id: Option<ProductTypeId>,
) -> Category {
    let unique_id = Uuid::new_v4().simple().to_string();

    let category = Category::create(
        format!("دسته آزمایشی {unique_id}"),
        format!("Test Category {unique_id}"),
        format!("test-category-{unique_id}"),
        Some("Category created for integration testing".to_string()),
        0,
        None,
        product_type_id,
    )
    .expect("Failed to build test category");

    repository
        .insert(category)
        .await
        .expect("Failed to insert test category")
}

async fn delete_category(repository: &PostgresCategoryRepository, category_id: CategoryId) {
    repository
        .delete(category_id)
        .await
        .expect("Failed to delete test category");
}

#[tokio::test]
async fn should_replace_list_and_remove_filters_in_configured_order() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let category_repository = PostgresCategoryRepository::new(pool.clone());
    let filter_repository = PostgresCategoryFilterRepository::new(pool.clone());
    let attribute_repository = PostgresAttributeRepository::new(pool.clone());
    let mut attribute_fixtures = AttributeFixtures::new(&attribute_repository, pool);

    let category = create_category(&category_repository, None).await;
    let first = attribute_fixtures
        .create_active_text_attribute()
        .await
        .expect("Failed to create first attribute");
    let second = attribute_fixtures
        .create_active_text_attribute()
        .await
        .expect("Failed to create second attribute");

    // Replace with an explicit order: second attribute first.
    filter_repository
        .replace_filters(
            category.id(),
            vec![entry(second.id(), 1), entry(first.id(), 2)],
        )
        .await
        .expect("Failed to replace filters");

    let filters = filter_repository
        .list_filters(category.id())
        .await
        .expect("Failed to list filters");
    assert_eq!(filters, vec![entry(second.id(), 1), entry(first.id(), 2)]);

    // Replacing again swaps the whole configuration atomically.
    filter_repository
        .replace_filters(category.id(), vec![entry(first.id(), 1)])
        .await
        .expect("Failed to replace filters again");

    let filters = filter_repository
        .list_filters(category.id())
        .await
        .expect("Failed to list filters after replace");
    assert_eq!(filters, vec![entry(first.id(), 1)]);

    // Removing deletes just that entry; removing again reports NotFound.
    filter_repository
        .remove_filter(category.id(), first.id())
        .await
        .expect("Failed to remove filter");

    let filters = filter_repository
        .list_filters(category.id())
        .await
        .expect("Failed to list filters after remove");
    assert!(filters.is_empty());

    let missing = filter_repository
        .remove_filter(category.id(), first.id())
        .await;
    assert!(matches!(
        missing,
        Err(CategoryFilterRepositoryError::NotFound)
    ));

    delete_category(&category_repository, category.id()).await;
    attribute_fixtures
        .cleanup()
        .await
        .expect("Failed to cleanup test attributes");
}

/// Phase B core invariant: a category's filter configuration is
/// owned by the category. Changing the linked product type's
/// attributes afterwards must not silently change the category's
/// filters (the seed/backfill is a one-time copy).
#[tokio::test]
async fn should_not_change_filters_when_product_type_attributes_change() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");
    let guard = product_variant_guard(&pool);

    let category_repository = PostgresCategoryRepository::new(pool.clone());
    let filter_repository = PostgresCategoryFilterRepository::new(pool.clone());
    let attribute_repository = PostgresAttributeRepository::new(pool.clone());
    let product_type_repository = PostgresProductTypeRepository::new(pool.clone());
    let mut attribute_fixtures = AttributeFixtures::new(&attribute_repository, pool.clone());
    let mut product_type_fixtures = ProductTypeFixtures::new(&product_type_repository, pool);

    let product_type = product_type_fixtures
        .create_product_type()
        .await
        .expect("Failed to create product type");
    let seeded_attribute = attribute_fixtures
        .create_active_text_attribute()
        .await
        .expect("Failed to create seeded attribute");
    let later_attribute = attribute_fixtures
        .create_active_text_attribute()
        .await
        .expect("Failed to create later attribute");

    product_type_repository
        .attach_attribute(
            product_type.id(),
            seeded_attribute.id(),
            false,
            false,
            Arc::clone(&guard),
        )
        .await
        .expect("Failed to attach seeded attribute");

    let category = create_category(&category_repository, Some(product_type.id())).await;

    // One-time copy of the product type links into the category's own
    // configuration (what the migration backfill / seed endpoint does).
    filter_repository
        .replace_filters(category.id(), vec![entry(seeded_attribute.id(), 1)])
        .await
        .expect("Failed to seed filters");

    // The product type evolves: detach the seeded attribute, attach another.
    product_type_repository
        .detach_attribute(product_type.id(), seeded_attribute.id(), Arc::clone(&guard))
        .await
        .expect("Failed to detach seeded attribute");
    product_type_repository
        .attach_attribute(
            product_type.id(),
            later_attribute.id(),
            false,
            false,
            Arc::clone(&guard),
        )
        .await
        .expect("Failed to attach later attribute");

    // The category's filters are untouched by those changes.
    let filters = filter_repository
        .list_filters(category.id())
        .await
        .expect("Failed to list filters");
    assert_eq!(filters, vec![entry(seeded_attribute.id(), 1)]);

    delete_category(&category_repository, category.id()).await;
    product_type_fixtures
        .cleanup()
        .await
        .expect("Failed to cleanup test product types");
    attribute_fixtures
        .cleanup()
        .await
        .expect("Failed to cleanup test attributes");
}

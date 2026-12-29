use diesel::{sql_query, sql_types};
use diesel_async::RunQueryDsl;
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

use crate::common::{
    database,
    fixtures::{AttributeFixtures, ProductTypeFixtures},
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
        .attach_attribute(product_type.id(), seeded_attribute.id(), false, false)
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
        .detach_attribute(product_type.id(), seeded_attribute.id())
        .await
        .expect("Failed to detach seeded attribute");
    product_type_repository
        .attach_attribute(product_type.id(), later_attribute.id(), false, false)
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

#[tokio::test]
async fn replace_filters_waits_on_category_row_lock() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let category_repository = PostgresCategoryRepository::new(pool.clone());
    let filter_repository = PostgresCategoryFilterRepository::new(pool.clone());
    let attribute_repository = PostgresAttributeRepository::new(pool.clone());
    let mut attribute_fixtures = AttributeFixtures::new(&attribute_repository, pool.clone());

    let category = create_category(&category_repository, None).await;
    let attribute = attribute_fixtures
        .create_active_text_attribute()
        .await
        .expect("active attribute creates");

    // Hold the category row lock in a raw transaction: the
    // replacement must wait (deterministically — the lock is
    // acquired before the replacement task starts), then commit
    // atomically once the blocker releases.
    let mut blocker = pool.get().await.expect("blocker connection");
    sql_query("BEGIN")
        .execute(&mut blocker)
        .await
        .expect("blocker begins");
    sql_query("SELECT id FROM categories WHERE id = $1 FOR UPDATE")
        .bind::<sql_types::Uuid, _>(category.id().value())
        .execute(&mut blocker)
        .await
        .expect("category row locked");

    let replacement_repository = PostgresCategoryFilterRepository::new(pool.clone());
    let category_id = category.id();
    let attribute_id = attribute.id();
    let replace_handle = tokio::spawn(async move {
        replacement_repository
            .replace_filters(category_id, vec![entry(attribute_id, 1)])
            .await
    });

    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    assert!(
        !replace_handle.is_finished(),
        "replace_filters must wait on the category row lock"
    );

    sql_query("COMMIT")
        .execute(&mut blocker)
        .await
        .expect("blocker commits");

    replace_handle
        .await
        .expect("replace task completes")
        .expect("replace succeeds after the lock releases");

    let filters = filter_repository
        .list_filters(category.id())
        .await
        .expect("Failed to list filters");
    assert_eq!(filters, vec![entry(attribute.id(), 1)]);

    delete_category(&category_repository, category.id()).await;
    attribute_fixtures
        .cleanup()
        .await
        .expect("Failed to cleanup test attributes");
}

#[tokio::test]
async fn concurrent_replace_filters_never_mix_configurations() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let category_repository = PostgresCategoryRepository::new(pool.clone());
    let filter_repository = PostgresCategoryFilterRepository::new(pool.clone());
    let attribute_repository = PostgresAttributeRepository::new(pool.clone());
    let mut attribute_fixtures = AttributeFixtures::new(&attribute_repository, pool.clone());

    let category = create_category(&category_repository, None).await;
    let first_attribute = attribute_fixtures
        .create_active_text_attribute()
        .await
        .expect("first attribute creates");
    let second_attribute = attribute_fixtures
        .create_active_text_attribute()
        .await
        .expect("second attribute creates");

    let first_repository = PostgresCategoryFilterRepository::new(pool.clone());
    let second_repository = PostgresCategoryFilterRepository::new(pool.clone());
    let category_id = category.id();

    let (first_result, second_result) = tokio::join!(
        first_repository.replace_filters(
            category_id,
            vec![
                entry(first_attribute.id(), 1),
                entry(second_attribute.id(), 2)
            ],
        ),
        second_repository.replace_filters(category_id, vec![entry(second_attribute.id(), 1)]),
    );

    first_result.expect("first replacement succeeds");
    second_result.expect("second replacement succeeds");

    // Serialized by the category row lock: the final configuration
    // is exactly one of the two complete configurations, never a
    // mixture of both.
    let filters = filter_repository
        .list_filters(category.id())
        .await
        .expect("Failed to list filters");

    let first_configuration = vec![
        entry(first_attribute.id(), 1),
        entry(second_attribute.id(), 2),
    ];
    let second_configuration = vec![entry(second_attribute.id(), 1)];

    assert!(
        filters == first_configuration || filters == second_configuration,
        "final configuration must be one complete replacement, got: {filters:?}"
    );

    delete_category(&category_repository, category.id()).await;
    attribute_fixtures
        .cleanup()
        .await
        .expect("Failed to cleanup test attributes");
}

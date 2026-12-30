use chrono::Utc;
use uuid::Uuid;

use byjens_shop::{
    features::{
        attribute::infrastructure::persistence::PostgresAttributeRepository,
        category::{
            application::ports::CategoryRepository,
            domain::{Category, CategoryId},
            infrastructure::persistence::PostgresCategoryRepository,
        },
        product::{
            application::{
                dtos::ProductListFilter,
                ports::{ProductRepository, ProductRepositoryError},
            },
            domain::{Product, ProductId},
            infrastructure::persistence::PostgresProductRepository,
        },
        product_type::{
            application::ports::ProductTypeRepository,
            infrastructure::persistence::PostgresProductTypeRepository,
        },
    },
    shared::{
        kernel::{ProductTypeAxisConfigVersionId, ProductTypeId},
        pagination::Pagination,
    },
};

use crate::common::{database, fixtures::ProductFixtures};

/// Category membership is a set: reads order by
/// (created_at, category_id), so multi-category assertions
/// compare unordered.
fn assert_category_set(actual: &[CategoryId], expected: &[CategoryId]) {
    let mut actual: Vec<CategoryId> = actual.to_vec();
    actual.sort_by_key(|id| id.value());

    let mut expected: Vec<CategoryId> = expected.to_vec();
    expected.sort_by_key(|id| id.value());

    assert_eq!(actual, expected);
}

async fn create_category(
    repository: &PostgresCategoryRepository,
    parent_id: Option<CategoryId>,
) -> Category {
    let unique_id = Uuid::new_v4().simple().to_string();

    let category = Category::create(
        format!("دسته آزمایشی {unique_id}"),
        format!("Test Category {unique_id}"),
        format!("test-category-{unique_id}"),
        Some("Category created for integration testing".to_string()),
        0,
        parent_id,
        None,
    )
    .expect("Failed to build test category");

    repository
        .insert(category)
        .await
        .expect("Failed to insert test category")
}

async fn insert_product(
    repository: &PostgresProductRepository,
    product_type_id: ProductTypeId,
    axis_config_version_id: ProductTypeAxisConfigVersionId,
    category_ids: Vec<CategoryId>,
) -> Product {
    let unique_id = Uuid::new_v4().simple().to_string();

    let mut product = Product::create(
        ProductId::new(),
        format!("محصول آزمایشی {unique_id}"),
        format!("Test Product {unique_id}"),
        format!("test-product-{unique_id}"),
        Some("Product created for integration testing".to_string()),
        product_type_id,
        axis_config_version_id,
        Utc::now(),
    )
    .expect("Failed to build test product");

    product.set_categories(category_ids);

    repository
        .insert(product.clone())
        .await
        .expect("Failed to insert test product");

    repository
        .find_by_id(product.id())
        .await
        .expect("Failed to reload test product")
        .expect("Test product should exist")
}

async fn cleanup(
    product_repository: &PostgresProductRepository,
    category_repository: &PostgresCategoryRepository,
    product_ids: &[ProductId],
    category_ids: &[CategoryId],
    fixtures: ProductFixtures<'_>,
) {
    for product_id in product_ids {
        let _ = product_repository.delete(*product_id).await;
    }

    for category_id in category_ids {
        let _ = category_repository.delete(*category_id).await;
    }

    fixtures
        .cleanup()
        .await
        .expect("Failed to cleanup test fixtures");
}

#[tokio::test]
async fn should_assign_product_to_multiple_categories() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let product_repository = PostgresProductRepository::new(pool.clone());
    let category_repository = PostgresCategoryRepository::new(pool.clone());
    let attribute_repository = PostgresAttributeRepository::new(pool.clone());
    let mut fixtures = ProductFixtures::new(&product_repository, &attribute_repository, pool);

    let first = create_category(&category_repository, None).await;
    let second = create_category(&category_repository, None).await;
    let product_type_id = fixtures
        .create_product_type_id()
        .await
        .expect("Failed to create product type");
    let axis_config_version_id = fixtures
        .publish_axis_config_version(product_type_id)
        .await
        .expect("Failed to publish axis config version");

    let product = insert_product(
        &product_repository,
        product_type_id,
        axis_config_version_id,
        vec![first.id(), second.id()],
    )
    .await;

    assert_category_set(product.category_ids(), &[first.id(), second.id()]);
    assert!(product.has_category(first.id()));
    assert!(product.has_category(second.id()));

    cleanup(
        &product_repository,
        &category_repository,
        &[product.id()],
        &[first.id(), second.id()],
        fixtures,
    )
    .await;
}

#[tokio::test]
async fn should_remove_one_membership_without_affecting_others() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let product_repository = PostgresProductRepository::new(pool.clone());
    let category_repository = PostgresCategoryRepository::new(pool.clone());
    let attribute_repository = PostgresAttributeRepository::new(pool.clone());
    let mut fixtures = ProductFixtures::new(&product_repository, &attribute_repository, pool);

    let first = create_category(&category_repository, None).await;
    let second = create_category(&category_repository, None).await;
    let product_type_id = fixtures
        .create_product_type_id()
        .await
        .expect("Failed to create product type");
    let axis_config_version_id = fixtures
        .publish_axis_config_version(product_type_id)
        .await
        .expect("Failed to publish axis config version");

    let product = insert_product(
        &product_repository,
        product_type_id,
        axis_config_version_id,
        vec![first.id(), second.id()],
    )
    .await;

    let mut product = product_repository
        .find_by_id(product.id())
        .await
        .expect("Failed to reload product")
        .expect("Product should exist");
    product.set_categories(vec![first.id()]);

    let (updated, has_variants) = product_repository
        .update(product, &[])
        .await
        .expect("Failed to update product memberships");
    assert!(!has_variants, "fixture product has no variants");
    assert_eq!(updated.category_ids(), [first.id()]);

    // The other category itself is untouched.
    let second_still_exists = category_repository
        .find_by_id(second.id())
        .await
        .expect("Failed to load second category");
    assert!(second_still_exists.is_some());

    cleanup(
        &product_repository,
        &category_repository,
        &[updated.id()],
        &[first.id(), second.id()],
        fixtures,
    )
    .await;
}

#[tokio::test]
async fn should_replace_memberships_atomically_and_reject_unknown_category() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let product_repository = PostgresProductRepository::new(pool.clone());
    let category_repository = PostgresCategoryRepository::new(pool.clone());
    let attribute_repository = PostgresAttributeRepository::new(pool.clone());
    let mut fixtures = ProductFixtures::new(&product_repository, &attribute_repository, pool);

    let first = create_category(&category_repository, None).await;
    let second = create_category(&category_repository, None).await;
    let third = create_category(&category_repository, None).await;
    let product_type_id = fixtures
        .create_product_type_id()
        .await
        .expect("Failed to create product type");
    let axis_config_version_id = fixtures
        .publish_axis_config_version(product_type_id)
        .await
        .expect("Failed to publish axis config version");

    let product = insert_product(
        &product_repository,
        product_type_id,
        axis_config_version_id,
        vec![first.id()],
    )
    .await;

    // Wholesale replacement.
    let product_id = product.id();
    let mut product = product_repository
        .find_by_id(product_id)
        .await
        .expect("Failed to reload product")
        .expect("Product should exist");
    product.set_categories(vec![second.id(), third.id()]);

    let (updated, has_variants) = product_repository
        .update(product, &[])
        .await
        .expect("Failed to replace memberships");
    assert!(!has_variants, "fixture product has no variants");
    assert_category_set(updated.category_ids(), &[second.id(), third.id()]);

    // An update naming a nonexistent category fails as a whole:
    // the previous memberships survive untouched.
    let mut product = product_repository
        .find_by_id(product_id)
        .await
        .expect("Failed to reload product")
        .expect("Product should exist");
    product.set_categories(vec![second.id(), CategoryId::new()]);

    let result = product_repository.update(product, &[]).await;
    assert!(matches!(
        result,
        Err(ProductRepositoryError::CategoryNotFound)
    ));

    let reloaded = product_repository
        .find_by_id(product_id)
        .await
        .expect("Failed to reload product after rejected update")
        .expect("Product should exist");
    assert_category_set(reloaded.category_ids(), &[second.id(), third.id()]);

    cleanup(
        &product_repository,
        &category_repository,
        &[product_id],
        &[first.id(), second.id(), third.id()],
        fixtures,
    )
    .await;
}

#[tokio::test]
async fn should_filter_by_exact_category_without_parent_inheritance() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let product_repository = PostgresProductRepository::new(pool.clone());
    let category_repository = PostgresCategoryRepository::new(pool.clone());
    let attribute_repository = PostgresAttributeRepository::new(pool.clone());
    let mut fixtures = ProductFixtures::new(&product_repository, &attribute_repository, pool);

    let parent = create_category(&category_repository, None).await;
    let child = create_category(&category_repository, Some(parent.id())).await;
    let product_type_id = fixtures
        .create_product_type_id()
        .await
        .expect("Failed to create product type");
    let axis_config_version_id = fixtures
        .publish_axis_config_version(product_type_id)
        .await
        .expect("Failed to publish axis config version");

    // Member of the child only — NOT of the parent.
    let product = insert_product(
        &product_repository,
        product_type_id,
        axis_config_version_id,
        vec![child.id()],
    )
    .await;

    let by_parent = product_repository
        .list(ProductListFilter {
            pagination: Pagination::new(Some(1), Some(100)),
            category_id: Some(parent.id()),
            search: None,
        })
        .await
        .expect("Failed to list products by parent category");
    assert!(
        !by_parent.items.iter().any(|item| item.id() == product.id()),
        "Child membership must not be inherited by the parent filter"
    );

    let by_child = product_repository
        .list(ProductListFilter {
            pagination: Pagination::new(Some(1), Some(100)),
            category_id: Some(child.id()),
            search: None,
        })
        .await
        .expect("Failed to list products by child category");
    assert!(
        by_child.items.iter().any(|item| item.id() == product.id()),
        "Exact child membership should match the child filter"
    );

    cleanup(
        &product_repository,
        &category_repository,
        &[product.id()],
        &[parent.id(), child.id()],
        fixtures,
    )
    .await;
}

#[tokio::test]
async fn should_keep_product_when_a_category_is_deleted() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let product_repository = PostgresProductRepository::new(pool.clone());
    let category_repository = PostgresCategoryRepository::new(pool.clone());
    let attribute_repository = PostgresAttributeRepository::new(pool.clone());
    let mut fixtures = ProductFixtures::new(&product_repository, &attribute_repository, pool);

    let first = create_category(&category_repository, None).await;
    let second = create_category(&category_repository, None).await;
    let product_type_id = fixtures
        .create_product_type_id()
        .await
        .expect("Failed to create product type");
    let axis_config_version_id = fixtures
        .publish_axis_config_version(product_type_id)
        .await
        .expect("Failed to publish axis config version");

    let product = insert_product(
        &product_repository,
        product_type_id,
        axis_config_version_id,
        vec![first.id(), second.id()],
    )
    .await;

    category_repository
        .delete(first.id())
        .await
        .expect("Failed to delete category");

    let reloaded = product_repository
        .find_by_id(product.id())
        .await
        .expect("Failed to reload product")
        .expect("Product should survive category deletion");
    assert_eq!(reloaded.category_ids(), [second.id()]);

    cleanup(
        &product_repository,
        &category_repository,
        &[product.id()],
        &[second.id()],
        fixtures,
    )
    .await;
}

#[tokio::test]
async fn should_not_change_memberships_when_product_type_attributes_change() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let product_repository = PostgresProductRepository::new(pool.clone());
    let category_repository = PostgresCategoryRepository::new(pool.clone());
    let attribute_repository = PostgresAttributeRepository::new(pool.clone());
    let product_type_repository = PostgresProductTypeRepository::new(pool.clone());
    let mut fixtures =
        ProductFixtures::new(&product_repository, &attribute_repository, pool.clone());

    let first_attribute = fixtures
        .create_text_attribute()
        .await
        .expect("Failed to create first attribute");
    let second_attribute = fixtures
        .create_text_attribute()
        .await
        .expect("Failed to create second attribute");

    let product_type_id = fixtures
        .create_active_product_type(&[first_attribute.id()])
        .await
        .expect("Failed to create product type");
    let axis_config_version_id = fixtures
        .publish_axis_config_version(product_type_id)
        .await
        .expect("Failed to publish axis config version");

    let category = create_category(&category_repository, None).await;
    let product = insert_product(
        &product_repository,
        product_type_id,
        axis_config_version_id,
        vec![category.id()],
    )
    .await;

    // The product type's links evolve: detach one, attach another.
    product_type_repository
        .detach_attribute(product_type_id, first_attribute.id())
        .await
        .expect("Failed to detach attribute");
    product_type_repository
        .attach_attribute(product_type_id, second_attribute.id(), false, false)
        .await
        .expect("Failed to attach attribute");

    let reloaded = product_repository
        .find_by_id(product.id())
        .await
        .expect("Failed to reload product")
        .expect("Product should exist");
    assert_eq!(reloaded.category_ids(), [category.id()]);

    cleanup(
        &product_repository,
        &category_repository,
        &[product.id()],
        &[category.id()],
        fixtures,
    )
    .await;
}

use chrono::Utc;

use byjens_shop::features::{
    attribute::{
        application::ports::AttributeRepository,
        domain::{
            AttributeOptionCode, AttributeOptionId, AttributeOptionTitleEn, AttributeOptionTitleFa,
        },
        infrastructure::persistence::PostgresAttributeRepository,
    },
    product::{
        application::ports::{ProductRepository, ProductRepositoryError},
        domain::{Product, ProductAttributeValue, ProductId},
        infrastructure::persistence::PostgresProductRepository,
    },
    product_type::{
        application::ports::ProductTypeRepository,
        infrastructure::persistence::PostgresProductTypeRepository,
    },
};

use byjens_shop::shared::kernel::ProductTypeId;

use crate::common::{database, fixtures::ProductFixtures};

#[tokio::test]
async fn should_update_product_details_and_replace_attribute_values() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let product_repository = PostgresProductRepository::new(pool.clone());
    let attribute_repository = PostgresAttributeRepository::new(pool.clone());

    let mut fixtures =
        ProductFixtures::new(&product_repository, &attribute_repository, pool.clone());

    let text_attribute = fixtures
        .create_text_attribute()
        .await
        .expect("Failed to create text attribute");

    let (select_attribute, option_id) = fixtures
        .create_select_attribute()
        .await
        .expect("Failed to create select attribute");

    let product = fixtures
        .create_product_with_values(vec![
            ProductAttributeValue::with_value(text_attribute.id(), "18 months warranty")
                .expect("Invalid text attribute value"),
        ])
        .await
        .expect("Failed to create product");

    // The repository update validates newly added values against
    // the product type's links (§1): link the select attribute to
    // the product's type first.
    let product_type_repository = PostgresProductTypeRepository::new(pool);
    product_type_repository
        .attach_attribute(
            product.product_type_id(),
            select_attribute.id(),
            false,
            false,
        )
        .await
        .expect("select attribute attaches to product type");

    let mut updated = product.clone();
    updated
        .change_title_en("Updated Smartphone")
        .expect("Invalid English title");
    updated
        .remove_attribute_value(text_attribute.id())
        .expect("Attribute value should exist");
    updated.set_attribute_value(ProductAttributeValue::with_option(
        select_attribute.id(),
        option_id,
    ));

    let (result, has_variants) = product_repository
        .update(updated, &[])
        .await
        .expect("Failed to update product");

    assert!(!has_variants, "fixture product has no variants");
    assert_eq!(result.title_en().as_str(), "Updated Smartphone");
    assert_eq!(result.attribute_values().len(), 1);
    assert_eq!(result.attribute_values()[0].option_id(), Some(option_id));
    assert!(
        result.updated_at() >= result.created_at(),
        "Updated product should not have an updated_at earlier than its creation"
    );

    let found = product_repository
        .find_by_id(product.id())
        .await
        .expect("Failed to find product")
        .expect("Product should exist");

    assert_eq!(found.title_en().as_str(), "Updated Smartphone");
    assert_eq!(found.attribute_values().len(), 1);
    assert_eq!(
        found.attribute_values()[0].attribute_id(),
        select_attribute.id()
    );

    fixtures
        .cleanup()
        .await
        .expect("Failed to cleanup test products");
}

#[tokio::test]
async fn should_preserve_existing_product_option_value_after_option_deactivation() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let product_repository = PostgresProductRepository::new(pool.clone());
    let attribute_repository = PostgresAttributeRepository::new(pool.clone());
    let mut fixtures = ProductFixtures::new(&product_repository, &attribute_repository, pool);

    let (attribute, option_id) = fixtures
        .create_select_attribute()
        .await
        .expect("Failed to create select attribute");
    let product = fixtures
        .create_product_with_values(vec![ProductAttributeValue::with_option(
            attribute.id(),
            option_id,
        )])
        .await
        .expect("Failed to create product with selected option");

    let mut current_attribute = attribute_repository
        .find_by_id(attribute.id())
        .await
        .expect("Load attribute")
        .expect("Attribute exists");
    let expected_updated_at = current_attribute.updated_at();
    current_attribute
        .add_option(
            AttributeOptionId::new(),
            AttributeOptionCode::new("blue").expect("Valid option code"),
            AttributeOptionTitleFa::new("آبی").expect("Valid option title"),
            AttributeOptionTitleEn::new("Blue").expect("Valid option title"),
            Utc::now(),
        )
        .expect("Second active option should be added");
    current_attribute = attribute_repository
        .update(current_attribute, expected_updated_at)
        .await
        .expect("Add second option");

    let expected_updated_at = current_attribute.updated_at();
    current_attribute
        .deactivate_option(option_id, Utc::now())
        .expect("One active option remains");
    attribute_repository
        .update(current_attribute, expected_updated_at)
        .await
        .expect("Deactivate selected option");

    let reloaded_product = product_repository
        .find_by_id(product.id())
        .await
        .expect("Load product")
        .expect("Product exists");
    assert_eq!(reloaded_product.attribute_values().len(), 1);
    assert_eq!(
        reloaded_product.attribute_values()[0].option_id(),
        Some(option_id)
    );

    fixtures.cleanup().await.expect("cleanup");
}

#[tokio::test]
async fn should_return_not_found_when_updating_nonexistent_product() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let product_repository = PostgresProductRepository::new(pool);

    let product = Product::create(
        ProductId::new(),
        "محصول آزمایشی",
        "Test Product",
        "nonexistent-test-product",
        None,
        ProductTypeId::new(),
        byjens_shop::shared::kernel::ProductTypeAxisConfigVersionId::new(),
        Utc::now(),
    )
    .expect("Invalid product");

    let result = product_repository.update(product, &[]).await;

    assert!(matches!(result, Err(ProductRepositoryError::NotFound)));
}

#[tokio::test]
async fn should_return_conflict_when_product_was_modified_since_it_was_loaded() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let product_repository = PostgresProductRepository::new(pool.clone());
    let attribute_repository = PostgresAttributeRepository::new(pool.clone());

    let mut fixtures = ProductFixtures::new(&product_repository, &attribute_repository, pool);

    let product = fixtures
        .create_product()
        .await
        .expect("Failed to create product");

    // Two copies loaded at the same version, as two concurrent requests
    // would see the product.
    let stale = product.clone();

    let mut first = product;
    first
        .change_title_en("First Update")
        .expect("Invalid English title");

    let (_, has_variants) = product_repository
        .update(first, &[])
        .await
        .expect("First update should succeed");
    assert!(!has_variants, "fixture product has no variants");

    let result = product_repository.update(stale, &[]).await;

    assert!(matches!(result, Err(ProductRepositoryError::Conflict)));

    fixtures
        .cleanup()
        .await
        .expect("Failed to cleanup test products");
}

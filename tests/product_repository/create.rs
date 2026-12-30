use chrono::Utc;

use byjens_shop::features::{
    attribute::infrastructure::persistence::PostgresAttributeRepository,
    product::{
        application::ports::{ProductRepository, ProductRepositoryError},
        domain::{Product, ProductAttributeValue, ProductId},
        infrastructure::persistence::PostgresProductRepository,
    },
};

use crate::common::{database, fixtures::ProductFixtures};

#[tokio::test]
async fn should_insert_product_with_attribute_values() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let product_repository = PostgresProductRepository::new(pool.clone());
    let attribute_repository = PostgresAttributeRepository::new(pool.clone());

    let mut fixtures = ProductFixtures::new(&product_repository, &attribute_repository, pool);

    let text_attribute = fixtures
        .create_text_attribute()
        .await
        .expect("Failed to create text attribute");

    let (select_attribute, option_id) = fixtures
        .create_select_attribute()
        .await
        .expect("Failed to create select attribute");
    let select_attribute_id = select_attribute.id();

    let product = fixtures
        .create_product_with_values(vec![
            ProductAttributeValue::with_value(text_attribute.id(), "18 months warranty")
                .expect("Invalid text attribute value"),
            ProductAttributeValue::with_option(select_attribute_id, option_id),
        ])
        .await
        .expect("Failed to create product");

    let found = product_repository
        .find_by_id(product.id())
        .await
        .expect("Failed to find product")
        .expect("Product should exist");

    assert_eq!(found.attribute_values().len(), 2);

    let text_value = found
        .attribute_values()
        .iter()
        .find(|value| value.attribute_id() == text_attribute.id())
        .expect("Text attribute value should be persisted");
    assert_eq!(text_value.value(), Some("18 months warranty"));
    assert_eq!(text_value.option_id(), None);

    let option_value = found
        .attribute_values()
        .iter()
        .find(|value| value.attribute_id() == select_attribute_id)
        .expect("Option attribute value should be persisted");
    assert_eq!(option_value.option_id(), Some(option_id));
    assert_eq!(option_value.value(), None);

    fixtures
        .cleanup()
        .await
        .expect("Failed to cleanup test products");
}

#[tokio::test]
async fn should_return_duplicate_slug_when_inserting_product_with_existing_slug() {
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

    let duplicate = Product::create(
        ProductId::new(),
        "محصول تکراری",
        "Duplicate Product",
        product.slug().as_str().to_owned(),
        None,
        product.product_type_id(),
        product.axis_config_version_id(),
        Utc::now(),
    )
    .expect("Invalid duplicate product");

    let result = product_repository.insert(duplicate).await;

    assert!(matches!(result, Err(ProductRepositoryError::DuplicateSlug)));

    fixtures
        .cleanup()
        .await
        .expect("Failed to cleanup test products");
}

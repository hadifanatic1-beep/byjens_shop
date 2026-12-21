use byjens_shop::features::{
    attribute::infrastructure::persistence::PostgresAttributeRepository,
    product::{
        application::ports::ProductRepository,
        domain::{ProductAttributeValue, ProductSlug},
        infrastructure::persistence::PostgresProductRepository,
    },
};

use crate::common::{database, fixtures::ProductFixtures};

#[tokio::test]
async fn should_find_product_by_slug_with_attribute_values() {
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

    let product = fixtures
        .create_product_with_values(vec![
            ProductAttributeValue::with_value(text_attribute.id(), "18 months warranty")
                .expect("Invalid text attribute value"),
        ])
        .await
        .expect("Failed to create product");

    let found = product_repository
        .find_by_slug(product.slug())
        .await
        .expect("Failed to find product")
        .expect("Product should exist");

    assert_eq!(found.id(), product.id());
    assert_eq!(found.attribute_values().len(), 1);
    assert_eq!(
        found.attribute_values()[0].value(),
        Some("18 months warranty")
    );

    fixtures
        .cleanup()
        .await
        .expect("Failed to cleanup test products");
}

#[tokio::test]
async fn should_return_none_when_product_slug_does_not_exist() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let product_repository = PostgresProductRepository::new(pool);

    let slug = ProductSlug::new("nonexistent-test-product").expect("Invalid slug");

    let result = product_repository
        .find_by_slug(&slug)
        .await
        .expect("Find operation should succeed");

    assert!(result.is_none());
}

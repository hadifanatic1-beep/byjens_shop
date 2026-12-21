use byjens_shop::features::{
    attribute::infrastructure::persistence::PostgresAttributeRepository,
    product::{
        application::ports::ProductRepository, domain::ProductId,
        infrastructure::persistence::PostgresProductRepository,
    },
};

use crate::common::{database, fixtures::ProductFixtures};

#[tokio::test]
async fn should_find_product_by_id() {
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

    let found = product_repository
        .find_by_id(product.id())
        .await
        .expect("Failed to find product")
        .expect("Product should exist");

    assert_eq!(found.id(), product.id());
    assert_eq!(found.title_fa(), product.title_fa());
    assert_eq!(found.title_en(), product.title_en());
    assert_eq!(found.slug(), product.slug());
    assert_eq!(found.description(), product.description());
    assert!(found.attribute_values().is_empty());

    fixtures
        .cleanup()
        .await
        .expect("Failed to cleanup test products");
}

#[tokio::test]
async fn should_return_none_when_product_id_does_not_exist() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let product_repository = PostgresProductRepository::new(pool);

    let result = product_repository
        .find_by_id(ProductId::new())
        .await
        .expect("Find operation should succeed");

    assert!(result.is_none());
}

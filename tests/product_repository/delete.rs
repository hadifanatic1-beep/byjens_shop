use byjens_shop::features::{
    attribute::infrastructure::persistence::PostgresAttributeRepository,
    product::{
        application::ports::{ProductRepository, ProductRepositoryError},
        domain::{ProductAttributeValue, ProductId},
        infrastructure::persistence::PostgresProductRepository,
    },
};

use crate::common::{database, fixtures::ProductFixtures};

#[tokio::test]
async fn should_delete_product_with_its_attribute_values() {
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

    let product_id = product.id();

    product_repository
        .delete(product_id)
        .await
        .expect("Failed to delete product");

    let result = product_repository
        .find_by_id(product_id)
        .await
        .expect("Failed to find product");

    assert!(result.is_none(), "Product should not exist after deletion");

    fixtures
        .cleanup()
        .await
        .expect("Failed to cleanup test products");
}

#[tokio::test]
async fn should_return_not_found_when_deleting_nonexistent_product() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let product_repository = PostgresProductRepository::new(pool);

    let result = product_repository.delete(ProductId::new()).await;

    assert!(matches!(result, Err(ProductRepositoryError::NotFound)));
}

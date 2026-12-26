use byjens_shop::features::product_type::{
    application::ports::ProductTypeRepository,
    domain::ProductTypeId,
    infrastructure::persistence::PostgresProductTypeRepository,
};

use crate::common::{database, fixtures::ProductTypeFixtures};

#[tokio::test]
async fn should_return_none_for_missing_product_type() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let repository = PostgresProductTypeRepository::new(pool);

    let found = repository
        .find_by_id(ProductTypeId::new())
        .await
        .expect("Failed to find product type");

    assert!(found.is_none());
}

#[tokio::test]
async fn should_find_product_type_by_id() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let repository = PostgresProductTypeRepository::new(pool.clone());
    let mut fixtures = ProductTypeFixtures::new(&repository, pool);

    let product_type = fixtures
        .create_product_type()
        .await
        .expect("Failed to create product type");

    let found = repository
        .find_by_id(product_type.id())
        .await
        .expect("Failed to find product type")
        .expect("Product type should exist");

    assert_eq!(found.id(), product_type.id());
    assert_eq!(found.title_fa(), product_type.title_fa());

    fixtures
        .cleanup()
        .await
        .expect("Failed to cleanup test product types");
}

use byjens_shop::features::product_type::{
    application::ports::ProductTypeRepository,
    domain::ProductTypeCode,
    infrastructure::persistence::PostgresProductTypeRepository,
};

use crate::common::{database, fixtures::ProductTypeFixtures};

#[tokio::test]
async fn should_find_product_type_by_code() {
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
        .find_by_code(product_type.code())
        .await
        .expect("Failed to find product type by code")
        .expect("Product type should exist");

    assert_eq!(found.id(), product_type.id());

    fixtures
        .cleanup()
        .await
        .expect("Failed to cleanup test product types");
}

#[tokio::test]
async fn should_return_none_for_missing_code() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let repository = PostgresProductTypeRepository::new(pool);
    let code = ProductTypeCode::new("no-such-product-type").expect("valid code");

    let found = repository
        .find_by_code(&code)
        .await
        .expect("Failed to find product type by code");

    assert!(found.is_none());
}

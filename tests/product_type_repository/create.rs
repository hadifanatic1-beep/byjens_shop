use byjens_shop::features::product_type::{
    application::ports::{ProductTypeRepository, ProductTypeRepositoryError},
    domain::{ProductType, ProductTypeId, ProductTypeStatus, ProductTypeTitleEn},
    infrastructure::persistence::PostgresProductTypeRepository,
};

use crate::common::{database, fixtures::ProductTypeFixtures};

#[tokio::test]
async fn should_insert_product_type() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let repository = PostgresProductTypeRepository::new(pool.clone());
    let mut fixtures = ProductTypeFixtures::new(&repository, pool);

    let product_type = fixtures
        .create_active_product_type()
        .await
        .expect("Failed to create product type");

    let found = repository
        .find_by_id(product_type.id())
        .await
        .expect("Failed to find product type")
        .expect("Product type should exist");

    assert_eq!(found.code(), product_type.code());
    assert_eq!(found.status(), ProductTypeStatus::Active);
    assert_eq!(
        found.title_en(),
        &ProductTypeTitleEn::new("Smartphone").unwrap()
    );

    fixtures
        .cleanup()
        .await
        .expect("Failed to cleanup test product types");
}

#[tokio::test]
async fn should_return_duplicate_code_when_inserting_product_type_with_existing_code() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let repository = PostgresProductTypeRepository::new(pool.clone());
    let mut fixtures = ProductTypeFixtures::new(&repository, pool);

    let product_type = fixtures
        .create_product_type()
        .await
        .expect("Failed to create product type");

    let duplicate = ProductType::create(
        ProductTypeId::new(),
        product_type.code().clone(),
        product_type.title_fa().clone(),
        product_type.title_en().clone(),
        None,
        chrono::Utc::now(),
    )
    .expect("Failed to build duplicate product type");

    let result = repository.insert(duplicate).await;

    assert!(matches!(
        result,
        Err(ProductTypeRepositoryError::DuplicateCode)
    ));

    fixtures
        .cleanup()
        .await
        .expect("Failed to cleanup test product types");
}

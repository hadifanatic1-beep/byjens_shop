use chrono::Utc;

use byjens_shop::features::product_type::{
    application::ports::{ProductTypeRepository, ProductTypeRepositoryError},
    domain::{ProductTypeTitleEn, ProductTypeTitleFa},
    infrastructure::persistence::PostgresProductTypeRepository,
};

use crate::common::{database, fixtures::ProductTypeFixtures};

#[tokio::test]
async fn should_update_product_type_details_with_optimistic_locking() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let repository = PostgresProductTypeRepository::new(pool.clone());
    let mut fixtures = ProductTypeFixtures::new(&repository, pool);

    let product_type = fixtures
        .create_product_type()
        .await
        .expect("Failed to create product type");

    // Reload so the aggregate carries the timestamps exactly as stored.
    let mut product_type = repository
        .find_by_id(product_type.id())
        .await
        .expect("Failed to find product type")
        .expect("Product type should exist");

    let expected_updated_at = product_type.updated_at();
    product_type
        .update_details(
            Some(ProductTypeTitleFa::new("موبایل").unwrap()),
            Some(ProductTypeTitleEn::new("Mobile").unwrap()),
            Some(Some("Updated description".to_owned())),
            Utc::now(),
        )
        .expect("Failed to update product type details");

    let updated = repository
        .update(product_type, expected_updated_at)
        .await
        .expect("Failed to update product type");

    assert_eq!(updated.title_en().as_str(), "Mobile");
    assert_eq!(updated.description(), Some("Updated description"));

    fixtures
        .cleanup()
        .await
        .expect("Failed to cleanup test product types");
}

#[tokio::test]
async fn should_return_conflict_when_updating_with_stale_version() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let repository = PostgresProductTypeRepository::new(pool.clone());
    let mut fixtures = ProductTypeFixtures::new(&repository, pool);

    let product_type = fixtures
        .create_product_type()
        .await
        .expect("Failed to create product type");

    let mut product_type = repository
        .find_by_id(product_type.id())
        .await
        .expect("Failed to find product type")
        .expect("Product type should exist");

    let expected_updated_at = product_type.updated_at();
    product_type
        .update_details(
            None,
            Some(ProductTypeTitleEn::new("Mobile").unwrap()),
            None,
            Utc::now(),
        )
        .expect("Failed to update product type details");

    repository
        .update(product_type.clone(), expected_updated_at)
        .await
        .expect("First update should succeed");

    let result = repository.update(product_type, expected_updated_at).await;

    assert!(matches!(result, Err(ProductTypeRepositoryError::Conflict)));

    fixtures
        .cleanup()
        .await
        .expect("Failed to cleanup test product types");
}

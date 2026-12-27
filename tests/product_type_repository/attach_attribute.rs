use byjens_shop::features::{
    attribute::infrastructure::persistence::PostgresAttributeRepository,
    product_type::{
        application::{
            ports::{ProductTypeReadRepository, ProductTypeRepository, ProductTypeRepositoryError},
            read_models::ProductTypeAttributeLink,
        },
        domain::ProductTypeStatus,
        infrastructure::persistence::{
            PostgresProductTypeReadRepository, PostgresProductTypeRepository,
        },
    },
};

use crate::common::{
    database,
    fixtures::{AttributeFixtures, ProductTypeFixtures, product_variant_guard},
};
use std::sync::Arc;

#[tokio::test]
async fn should_attach_and_detach_attribute() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");
    let guard = product_variant_guard(&pool);

    let product_type_repository = PostgresProductTypeRepository::new(pool.clone());
    let read_repository = PostgresProductTypeReadRepository::new(pool.clone());
    let attribute_repository = PostgresAttributeRepository::new(pool.clone());
    let mut product_type_fixtures =
        ProductTypeFixtures::new(&product_type_repository, pool.clone());
    let mut attribute_fixtures = AttributeFixtures::new(&attribute_repository, pool);

    let product_type = product_type_fixtures
        .create_active_product_type()
        .await
        .expect("Failed to create product type");
    let attribute = attribute_fixtures
        .create_active_text_attribute()
        .await
        .expect("Failed to create attribute");

    product_type_repository
        .attach_attribute(
            product_type.id(),
            attribute.id(),
            true,
            false,
            Arc::clone(&guard),
        )
        .await
        .expect("Failed to attach attribute");

    let links = product_type_repository
        .list_attribute_links(product_type.id())
        .await
        .expect("Failed to list attached attributes");

    assert_eq!(
        links,
        vec![ProductTypeAttributeLink {
            attribute_id: attribute.id(),
            is_required: true,
            is_variant_axis: false,
        }]
    );

    let snapshot = read_repository
        .find_snapshot(product_type.id())
        .await
        .expect("Failed to load snapshot")
        .expect("Snapshot should exist");

    assert_eq!(snapshot.status, ProductTypeStatus::Active);
    assert_eq!(
        snapshot.attributes,
        vec![ProductTypeAttributeLink {
            attribute_id: attribute.id(),
            is_required: true,
            is_variant_axis: false,
        }]
    );

    product_type_repository
        .detach_attribute(product_type.id(), attribute.id(), Arc::clone(&guard))
        .await
        .expect("Failed to detach attribute");

    let links = product_type_repository
        .list_attribute_links(product_type.id())
        .await
        .expect("Failed to list attached attributes");

    assert!(links.is_empty());

    product_type_fixtures
        .cleanup()
        .await
        .expect("Failed to cleanup test product types");
    attribute_fixtures
        .cleanup()
        .await
        .expect("Failed to cleanup test attributes");
}

#[tokio::test]
async fn should_return_duplicate_error_when_attach_is_repeated() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");
    let guard = product_variant_guard(&pool);

    let product_type_repository = PostgresProductTypeRepository::new(pool.clone());
    let attribute_repository = PostgresAttributeRepository::new(pool.clone());
    let mut product_type_fixtures =
        ProductTypeFixtures::new(&product_type_repository, pool.clone());
    let mut attribute_fixtures = AttributeFixtures::new(&attribute_repository, pool);

    let product_type = product_type_fixtures
        .create_product_type()
        .await
        .expect("Failed to create product type");
    let attribute = attribute_fixtures
        .create_active_text_attribute()
        .await
        .expect("Failed to create attribute");

    product_type_repository
        .attach_attribute(
            product_type.id(),
            attribute.id(),
            false,
            false,
            Arc::clone(&guard),
        )
        .await
        .expect("Failed to attach attribute");

    let result = product_type_repository
        .attach_attribute(
            product_type.id(),
            attribute.id(),
            false,
            false,
            Arc::clone(&guard),
        )
        .await;

    assert!(matches!(
        result,
        Err(ProductTypeRepositoryError::DuplicateAttributeLink)
    ));

    product_type_fixtures
        .cleanup()
        .await
        .expect("Failed to cleanup test product types");
    attribute_fixtures
        .cleanup()
        .await
        .expect("Failed to cleanup test attributes");
}

#[tokio::test]
async fn should_return_link_not_found_when_detaching_missing_attribute() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");
    let guard = product_variant_guard(&pool);

    let product_type_repository = PostgresProductTypeRepository::new(pool.clone());
    let attribute_repository = PostgresAttributeRepository::new(pool.clone());
    let mut product_type_fixtures =
        ProductTypeFixtures::new(&product_type_repository, pool.clone());
    let mut attribute_fixtures = AttributeFixtures::new(&attribute_repository, pool);

    let product_type = product_type_fixtures
        .create_product_type()
        .await
        .expect("Failed to create product type");
    let attribute = attribute_fixtures
        .create_active_text_attribute()
        .await
        .expect("Failed to create attribute");

    let result = product_type_repository
        .detach_attribute(product_type.id(), attribute.id(), Arc::clone(&guard))
        .await;

    assert!(matches!(
        result,
        Err(ProductTypeRepositoryError::AttributeLinkNotFound)
    ));

    product_type_fixtures
        .cleanup()
        .await
        .expect("Failed to cleanup test product types");
    attribute_fixtures
        .cleanup()
        .await
        .expect("Failed to cleanup test attributes");
}

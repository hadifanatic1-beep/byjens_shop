use byjens_shop::{
    features::product_type::{
        application::{
            dtos::ProductTypeListFilter,
            ports::ProductTypeReadRepository,
        },
        domain::ProductTypeStatus,
        infrastructure::persistence::{
            PostgresProductTypeReadRepository, PostgresProductTypeRepository,
        },
    },
    shared::pagination::Pagination,
};

use crate::common::{database, fixtures::ProductTypeFixtures};

#[tokio::test]
async fn should_list_product_types_with_status_filter() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let write_repository = PostgresProductTypeRepository::new(pool.clone());
    let read_repository = PostgresProductTypeReadRepository::new(pool.clone());
    let mut fixtures = ProductTypeFixtures::new(&write_repository, pool);

    fixtures
        .create_active_product_type()
        .await
        .expect("Failed to create product type");

    let result = read_repository
        .list(ProductTypeListFilter {
            search: None,
            status: Some(ProductTypeStatus::Active),
            pagination: Pagination::new(Some(1), Some(20)),
        })
        .await
        .expect("Failed to list product types");

    assert!(
        result
            .items
            .iter()
            .all(|item| item.status == ProductTypeStatus::Active)
    );

    fixtures
        .cleanup()
        .await
        .expect("Failed to cleanup test product types");
}

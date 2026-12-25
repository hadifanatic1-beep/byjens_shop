use byjens_shop::{
    features::{
        attribute::infrastructure::persistence::PostgresAttributeRepository,
        product::{
            application::{ProductListFilter, ports::ProductRepository},
            domain::ProductAttributeValue,
            infrastructure::persistence::PostgresProductRepository,
        },
    },
    shared::pagination::Pagination,
};

use crate::common::{database, fixtures::ProductFixtures};

#[tokio::test]
async fn should_list_products_with_attribute_values() {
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

    let result = product_repository
        .list(ProductListFilter {
            pagination: Pagination::new(Some(1), Some(100)),
            category_id: None,
            search: None,
        })
        .await
        .expect("Failed to list products");

    assert!(result.total >= 1);
    assert_eq!(result.page, 1);
    assert_eq!(result.per_page, 100);

    let found = result
        .items
        .iter()
        .find(|item| item.id() == product.id())
        .expect("Created product should be listed");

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

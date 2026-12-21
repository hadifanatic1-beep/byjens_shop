use byjens_shop::features::attribute::{
    application::ports::AttributeRepository, domain::AttributeCode,
    infrastructure::persistence::PostgresAttributeRepository,
};

use crate::common::{database, fixtures::AttributeFixtures};

#[tokio::test]
async fn should_find_attribute_by_code() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let repository = PostgresAttributeRepository::new(pool.clone());
    let mut fixtures = AttributeFixtures::new(&repository, pool);

    let attribute = fixtures
        .create_active_text_attribute()
        .await
        .expect("Failed to create attribute");

    let found = repository
        .find_by_code(attribute.code())
        .await
        .expect("Failed to find attribute")
        .expect("Attribute should exist");

    assert_eq!(found.id(), attribute.id());

    fixtures
        .cleanup()
        .await
        .expect("Failed to cleanup test attributes");
}

#[tokio::test]
async fn should_return_none_when_attribute_code_does_not_exist() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let repository = PostgresAttributeRepository::new(pool);

    let code = AttributeCode::new("nonexistent-attribute-code").expect("Invalid attribute code");

    let result = repository
        .find_by_code(&code)
        .await
        .expect("Find operation should succeed");

    assert!(result.is_none());
}

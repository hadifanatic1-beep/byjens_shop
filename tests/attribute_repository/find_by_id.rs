use byjens_shop::features::attribute::{
    application::ports::AttributeRepository, domain::AttributeId,
    infrastructure::persistence::PostgresAttributeRepository,
};

use crate::common::{database, fixtures::AttributeFixtures};

#[tokio::test]
async fn should_find_attribute_by_id_with_options() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let repository = PostgresAttributeRepository::new(pool.clone());
    let mut fixtures = AttributeFixtures::new(&repository, pool);

    let (attribute, _option_ids) = fixtures
        .create_active_select_attribute()
        .await
        .expect("Failed to create attribute");

    let found = repository
        .find_by_id(attribute.id())
        .await
        .expect("Failed to find attribute")
        .expect("Attribute should exist");

    assert_eq!(found.id(), attribute.id());
    assert_eq!(found.code().as_str(), attribute.code().as_str());
    assert_eq!(found.title_en().as_str(), "Color");
    assert_eq!(found.options().len(), 3);
    assert_eq!(found.options()[0].code().as_str(), "red");
    assert!(found.options().iter().all(|option| option.is_active()));

    fixtures
        .cleanup()
        .await
        .expect("Failed to cleanup test attributes");
}

#[tokio::test]
async fn should_return_none_when_attribute_id_does_not_exist() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let repository = PostgresAttributeRepository::new(pool);

    let result = repository
        .find_by_id(AttributeId::new())
        .await
        .expect("Find operation should succeed");

    assert!(result.is_none());
}

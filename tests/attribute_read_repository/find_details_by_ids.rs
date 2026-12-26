use byjens_shop::features::attribute::{
    application::ports::AttributeReadRepository,
    domain::{AttributeDataType, AttributeId},
    infrastructure::persistence::{PostgresAttributeReadRepository, PostgresAttributeRepository},
};

use crate::common::{database, fixtures::AttributeFixtures};

#[tokio::test]
async fn should_load_details_with_options_for_a_batch() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let repository = PostgresAttributeRepository::new(pool.clone());
    let read_repository = PostgresAttributeReadRepository::new(pool.clone());
    let mut fixtures = AttributeFixtures::new(&repository, pool);

    let (attribute, option_ids) = fixtures
        .create_active_select_attribute()
        .await
        .expect("Failed to create select attribute");

    let details = read_repository
        .find_details_by_ids(&[attribute.id()])
        .await
        .expect("Failed to load attribute details");
    let details = details
        .get(&attribute.id())
        .expect("Details should exist for the attribute");

    assert_eq!(details.attribute_id, attribute.id());
    assert_eq!(details.code, attribute.code().as_str());
    assert_eq!(details.title_en, "Color");
    assert_eq!(details.data_type, AttributeDataType::Select);
    assert!(details.unit.is_none());

    assert_eq!(details.options.len(), 3);
    assert_eq!(
        details
            .options
            .iter()
            .map(|option| option.id)
            .collect::<Vec<_>>(),
        option_ids
    );
    assert_eq!(details.options[0].code, "red");
    assert_eq!(details.options[0].title_en, "Red");

    fixtures
        .cleanup()
        .await
        .expect("Failed to cleanup test attributes");
}

#[tokio::test]
async fn should_load_multiple_details_and_return_empty_for_empty_batch() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let repository = PostgresAttributeRepository::new(pool.clone());
    let read_repository = PostgresAttributeReadRepository::new(pool.clone());
    let mut fixtures = AttributeFixtures::new(&repository, pool);

    let first = fixtures
        .create_active_text_attribute()
        .await
        .expect("Failed to create first text attribute");
    let (second, _) = fixtures
        .create_active_select_attribute()
        .await
        .expect("Failed to create second select attribute");

    let details = read_repository
        .find_details_by_ids(&[first.id(), second.id()])
        .await
        .expect("Batch load should succeed");

    assert_eq!(details.len(), 2);

    let text_details = details.get(&first.id()).expect("text attribute details");
    assert_eq!(text_details.data_type, AttributeDataType::Text);
    assert!(text_details.options.is_empty());

    let select_details = details.get(&second.id()).expect("select attribute details");
    assert_eq!(select_details.options.len(), 3);

    let empty = read_repository
        .find_details_by_ids(&[])
        .await
        .expect("Empty batch should succeed");
    assert!(empty.is_empty());

    fixtures
        .cleanup()
        .await
        .expect("Failed to cleanup test attributes");
}

#[tokio::test]
async fn should_omit_unknown_attributes_from_batch_details() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let read_repository = PostgresAttributeReadRepository::new(pool);

    let unknown_id = AttributeId::new();
    let result = read_repository
        .find_details_by_ids(&[unknown_id])
        .await
        .expect("Batch find operation should succeed");

    assert!(!result.contains_key(&unknown_id));
}

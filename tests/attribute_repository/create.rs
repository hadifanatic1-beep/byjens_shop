use chrono::Utc;

use byjens_shop::features::attribute::{
    application::ports::{AttributeRepository, AttributeRepositoryError},
    domain::{Attribute, AttributeDataType, AttributeId, AttributeTitleEn, AttributeTitleFa},
    infrastructure::persistence::PostgresAttributeRepository,
};

use crate::common::{database, fixtures::AttributeFixtures};

#[tokio::test]
async fn should_insert_attribute_with_options() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let repository = PostgresAttributeRepository::new(pool.clone());
    let mut fixtures = AttributeFixtures::new(&repository, pool);

    let (attribute, option_ids) = fixtures
        .create_active_select_attribute()
        .await
        .expect("Failed to create attribute");

    let found = repository
        .find_by_id(attribute.id())
        .await
        .expect("Failed to find attribute")
        .expect("Attribute should exist");

    assert_eq!(found.code(), attribute.code());
    assert_eq!(found.data_type(), AttributeDataType::Select);
    assert_eq!(found.status(), attribute.status());
    assert_eq!(found.options().len(), 3);
    assert_eq!(
        found
            .options()
            .iter()
            .map(|option| option.id())
            .collect::<Vec<_>>(),
        option_ids
    );
    assert_eq!(
        found
            .options()
            .iter()
            .map(|option| option.sort_order())
            .collect::<Vec<_>>(),
        vec![1, 2, 3]
    );

    fixtures
        .cleanup()
        .await
        .expect("Failed to cleanup test attributes");
}

#[tokio::test]
async fn should_return_duplicate_code_when_inserting_attribute_with_existing_code() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let repository = PostgresAttributeRepository::new(pool.clone());
    let mut fixtures = AttributeFixtures::new(&repository, pool);

    let existing = fixtures
        .create_active_text_attribute()
        .await
        .expect("Failed to create attribute");

    let duplicate = Attribute::create(
        AttributeId::new(),
        existing.code().clone(),
        AttributeTitleFa::new("رنگ").expect("Invalid Persian title"),
        AttributeTitleEn::new("Color").expect("Invalid English title"),
        None,
        AttributeDataType::Text,
        None,
        Utc::now(),
    )
    .expect("Invalid duplicate attribute");

    let result = repository.insert(duplicate).await;

    assert!(matches!(
        result,
        Err(AttributeRepositoryError::DuplicateCode)
    ));

    fixtures
        .cleanup()
        .await
        .expect("Failed to cleanup test attributes");
}

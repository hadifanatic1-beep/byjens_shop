use chrono::Utc;

use byjens_shop::features::attribute::{
    application::ports::{AttributeRepository, AttributeRepositoryError},
    domain::{
        Attribute, AttributeCode, AttributeDataType, AttributeId, AttributeOptionCode,
        AttributeOptionId, AttributeOptionTitleEn, AttributeOptionTitleFa, AttributeTitleEn,
        AttributeTitleFa,
    },
    infrastructure::persistence::PostgresAttributeRepository,
};

use crate::common::{database, fixtures::AttributeFixtures};

#[tokio::test]
async fn should_update_attribute_details_and_options() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let repository = PostgresAttributeRepository::new(pool.clone());
    let mut fixtures = AttributeFixtures::new(&repository, pool);

    let (created_attribute, option_ids) = fixtures
        .create_active_select_attribute()
        .await
        .expect("Failed to create attribute");
    let attribute = repository
        .find_by_id(created_attribute.id())
        .await
        .expect("Load persisted attribute")
        .expect("Attribute should exist");

    let mut updated = attribute.clone();
    updated
        .update_details(
            Some(AttributeTitleFa::new("رنگ جدید").expect("Invalid Persian title")),
            None,
            None,
            Utc::now(),
        )
        .expect("Invalid attribute details");
    updated
        .deactivate_option(option_ids[1], Utc::now())
        .expect("Option should be active");
    updated
        .add_option(
            AttributeOptionId::new(),
            AttributeOptionCode::new("yellow").expect("Invalid option code"),
            AttributeOptionTitleFa::new("زرد").expect("Invalid option Persian title"),
            AttributeOptionTitleEn::new("Yellow").expect("Invalid option English title"),
            Utc::now(),
        )
        .expect("Invalid attribute option");

    repository
        .update(updated, attribute.updated_at())
        .await
        .expect("Failed to update attribute");

    let found = repository
        .find_by_id(attribute.id())
        .await
        .expect("Failed to find attribute")
        .expect("Attribute should exist");

    assert_eq!(found.title_fa().as_str(), "رنگ جدید");
    assert_eq!(found.options().len(), 4);

    let green = found
        .options()
        .iter()
        .find(|option| option.code().as_str() == "green")
        .expect("Green option should exist");
    assert!(!green.is_active(), "Green option should be deactivated");

    let yellow = found
        .options()
        .iter()
        .find(|option| option.code().as_str() == "yellow")
        .expect("Yellow option should exist");
    assert_eq!(yellow.sort_order(), 4);

    fixtures
        .cleanup()
        .await
        .expect("Failed to cleanup test attributes");
}

#[tokio::test]
async fn should_return_not_found_when_updating_nonexistent_attribute() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let repository = PostgresAttributeRepository::new(pool);

    let attribute = Attribute::create(
        AttributeId::new(),
        AttributeCode::new("nonexistent-attribute").expect("Invalid attribute code"),
        AttributeTitleFa::new("ناموجود").expect("Invalid Persian title"),
        AttributeTitleEn::new("Nonexistent").expect("Invalid English title"),
        None,
        AttributeDataType::Text,
        None,
        Utc::now(),
    )
    .expect("Invalid attribute");

    let expected_updated_at = attribute.updated_at();
    let result = repository.update(attribute, expected_updated_at).await;

    assert!(matches!(result, Err(AttributeRepositoryError::NotFound)));
}

#[tokio::test]
async fn should_return_conflict_when_attribute_was_modified_since_it_was_loaded() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let repository = PostgresAttributeRepository::new(pool.clone());
    let mut fixtures = AttributeFixtures::new(&repository, pool);
    let (created_attribute, _) = fixtures
        .create_active_select_attribute()
        .await
        .expect("Failed to create attribute");
    let attribute = repository
        .find_by_id(created_attribute.id())
        .await
        .expect("Load persisted attribute")
        .expect("Attribute should exist");

    // This copy represents a second request that read the same persisted version.
    let stale = attribute.clone();
    let mut first = attribute;
    first
        .update_details(
            Some(AttributeTitleFa::new("به‌روزرسانی اول").expect("Invalid title")),
            None,
            None,
            Utc::now(),
        )
        .expect("Valid update");

    repository
        .update(first, stale.updated_at())
        .await
        .expect("First update should succeed");

    let result = repository.update(stale.clone(), stale.updated_at()).await;

    assert!(matches!(result, Err(AttributeRepositoryError::Conflict)));

    fixtures
        .cleanup()
        .await
        .expect("Failed to cleanup test attributes");
}

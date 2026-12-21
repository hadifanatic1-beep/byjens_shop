use chrono::Utc;

use byjens_shop::features::attribute::{
    application::ports::{AttributeRepository, AttributeRepositoryError},
    domain::{AttributeError, AttributeId, AttributeOptionId},
    infrastructure::persistence::PostgresAttributeRepository,
};

use crate::common::{database, fixtures::AttributeFixtures};

#[tokio::test]
async fn should_move_option_to_new_position() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let repository = PostgresAttributeRepository::new(pool.clone());
    let mut fixtures = AttributeFixtures::new(&repository, pool);

    let (attribute, option_ids) = fixtures
        .create_active_select_attribute()
        .await
        .expect("Failed to create attribute");

    repository
        .reorder_options(attribute.id(), option_ids[2], 1, Utc::now())
        .await
        .expect("Failed to reorder options");

    let found = repository
        .find_by_id(attribute.id())
        .await
        .expect("Failed to find attribute")
        .expect("Attribute should exist");

    assert_eq!(
        found
            .options()
            .iter()
            .map(|option| option.code().as_str())
            .collect::<Vec<_>>(),
        vec!["blue", "red", "green"]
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
async fn should_return_not_found_when_reordering_nonexistent_attribute() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let repository = PostgresAttributeRepository::new(pool);

    let result = repository
        .reorder_options(AttributeId::new(), AttributeOptionId::new(), 1, Utc::now())
        .await;

    assert!(matches!(result, Err(AttributeRepositoryError::NotFound)));
}

#[tokio::test]
async fn should_return_error_when_position_is_out_of_range() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let repository = PostgresAttributeRepository::new(pool.clone());
    let mut fixtures = AttributeFixtures::new(&repository, pool);

    let (attribute, option_ids) = fixtures
        .create_active_select_attribute()
        .await
        .expect("Failed to create attribute");

    let result = repository
        .reorder_options(attribute.id(), option_ids[0], 99, Utc::now())
        .await;

    assert!(matches!(
        result,
        Err(AttributeRepositoryError::Domain(
            AttributeError::InvalidSortPosition
        ))
    ));

    fixtures
        .cleanup()
        .await
        .expect("Failed to cleanup test attributes");
}

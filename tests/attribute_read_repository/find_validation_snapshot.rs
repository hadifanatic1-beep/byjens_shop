use byjens_shop::features::attribute::{
    application::ports::AttributeReadRepository,
    domain::{AttributeDataType, AttributeId, AttributeStatus},
    infrastructure::persistence::{PostgresAttributeReadRepository, PostgresAttributeRepository},
};

use crate::common::{database, fixtures::AttributeFixtures};

#[tokio::test]
async fn should_load_validation_snapshot_with_options() {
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

    let snapshot = read_repository
        .find_validation_snapshot(attribute.id())
        .await
        .expect("Failed to load validation snapshot")
        .expect("Snapshot should exist");

    assert_eq!(snapshot.status, AttributeStatus::Active);
    assert_eq!(snapshot.data_type, AttributeDataType::Select);
    assert_eq!(snapshot.options.len(), 3);
    assert_eq!(
        snapshot
            .options
            .iter()
            .map(|option| option.id)
            .collect::<Vec<_>>(),
        option_ids
    );
    assert!(snapshot.options.iter().all(|option| option.is_active));

    fixtures
        .cleanup()
        .await
        .expect("Failed to cleanup test attributes");
}

#[tokio::test]
async fn should_return_none_for_unknown_attribute() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let read_repository = PostgresAttributeReadRepository::new(pool);

    let result = read_repository
        .find_validation_snapshot(AttributeId::new())
        .await
        .expect("Find operation should succeed");

    assert!(result.is_none());
}

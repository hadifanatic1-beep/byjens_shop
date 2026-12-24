use byjens_shop::features::attribute::{
    application::ports::AttributeReadRepository,
    domain::{AttributeDataType, AttributeId, AttributeStatus},
    infrastructure::persistence::{PostgresAttributeReadRepository, PostgresAttributeRepository},
};

use crate::common::{database, fixtures::AttributeFixtures};

#[tokio::test]
async fn should_load_validation_snapshots_for_a_batch() {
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

    let snapshots = read_repository
        .find_validation_snapshots(&[attribute.id()])
        .await
        .expect("Failed to load validation snapshots");
    let snapshot = snapshots
        .get(&attribute.id())
        .expect("Snapshot should exist");

    assert_eq!(snapshot.attribute_id, attribute.id());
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
async fn should_load_multiple_snapshots_and_return_empty_for_empty_batch() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");
    let repository = PostgresAttributeRepository::new(pool.clone());
    let read_repository = PostgresAttributeReadRepository::new(pool.clone());
    let mut fixtures = AttributeFixtures::new(&repository, pool);

    let first = fixtures
        .create_active_text_attribute()
        .await
        .expect("first attribute");
    let second = fixtures
        .create_active_text_attribute()
        .await
        .expect("second attribute");
    let snapshots = read_repository
        .find_validation_snapshots(&[first.id(), second.id()])
        .await
        .expect("Batch load should succeed");
    assert_eq!(snapshots.len(), 2);
    assert!(snapshots.contains_key(&first.id()));
    assert!(snapshots.contains_key(&second.id()));

    let empty = read_repository
        .find_validation_snapshots(&[])
        .await
        .expect("Empty batch should succeed");
    assert!(empty.is_empty());

    fixtures.cleanup().await.expect("cleanup");
}

#[tokio::test]
async fn should_omit_unknown_attributes_from_batch_snapshots() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let read_repository = PostgresAttributeReadRepository::new(pool);

    let unknown_id = AttributeId::new();
    let result = read_repository
        .find_validation_snapshots(&[unknown_id])
        .await
        .expect("Batch find operation should succeed");

    assert!(!result.contains_key(&unknown_id));
}

mod common;

use chrono::Utc;
use uuid::Uuid;

use byjens_shop::features::delivery::{
    application::DeliveryAddressRepository,
    domain::DeliveryAddress,
    infrastructure::PostgresDeliveryAddressRepository,
};

use crate::common::database;

fn address(owner_user_id: Uuid, is_default: bool) -> DeliveryAddress {
    DeliveryAddress::new(
        owner_user_id,
        Some("Home".to_owned()),
        "Jane Doe",
        "+15550100",
        "US",
        Some("California".to_owned()),
        "San Francisco",
        Some("94105".to_owned()),
        "1 Market Street",
        None,
        Some(37.7936),
        Some(-122.3965),
        is_default,
        Utc::now(),
    )
    .expect("valid delivery address")
}

#[tokio::test]
async fn address_reads_are_owner_scoped_and_default_can_be_switched() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");
    let repository = PostgresDeliveryAddressRepository::new(pool);
    let owner = Uuid::new_v4();
    let other_owner = Uuid::new_v4();

    let first = address(owner, true);
    let second = address(owner, false);

    repository
        .insert(first.clone())
        .await
        .expect("Failed to insert first address");
    repository
        .insert(second.clone())
        .await
        .expect("Failed to insert second address");

    assert!(
        repository
            .find_by_id(other_owner, first.id())
            .await
            .expect("Owner-scoped lookup failed")
            .is_none()
    );
    assert!(
        repository
            .list_by_owner(other_owner)
            .await
            .expect("Owner-scoped list failed")
            .is_empty()
    );

    repository
        .set_default(owner, second.id(), Utc::now())
        .await
        .expect("Failed to switch default address");

    let addresses = repository
        .list_by_owner(owner)
        .await
        .expect("Failed to list addresses");
    assert_eq!(addresses.len(), 2);
    assert_eq!(
        addresses
            .iter()
            .filter(|item| item.is_default())
            .map(|item| item.id())
            .collect::<Vec<_>>(),
        vec![second.id()]
    );

    repository
        .delete(owner, first.id())
        .await
        .expect("Failed to delete first address");
    repository
        .delete(owner, second.id())
        .await
        .expect("Failed to delete second address");
}

#[tokio::test]
async fn concurrent_default_address_inserts_leave_exactly_one_default() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");
    let repository = PostgresDeliveryAddressRepository::new(pool);
    let owner = Uuid::new_v4();
    let first = address(owner, true);
    let second = address(owner, true);

    let (first_result, second_result) = tokio::join!(
        repository.insert(first.clone()),
        repository.insert(second.clone())
    );
    first_result.expect("First insert failed");
    second_result.expect("Second insert failed");

    let addresses = repository
        .list_by_owner(owner)
        .await
        .expect("Failed to list addresses");
    assert_eq!(addresses.len(), 2);
    assert_eq!(
        addresses.iter().filter(|item| item.is_default()).count(),
        1
    );

    repository
        .delete(owner, first.id())
        .await
        .expect("Failed to delete first address");
    repository
        .delete(owner, second.id())
        .await
        .expect("Failed to delete second address");
}

use diesel::{sql_query, sql_types};
use diesel_async::RunQueryDsl;

use byjens_shop::features::attribute::{
    application::ports::{AttributeReadRepository, AttributeRepository},
    domain::AttributeId,
    infrastructure::persistence::{PostgresAttributeReadRepository, PostgresAttributeRepository},
};

use crate::common::{database, fixtures::AttributeFixtures};

/// Phase B storefront contract: only active attributes with active
/// options are returned. Draft/archived attributes and inactive
/// options are excluded — unlike the historical `find_details_by_ids`
/// contract, which is unchanged.
#[tokio::test]
async fn should_return_only_active_attributes_and_active_options() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let repository = PostgresAttributeRepository::new(pool.clone());
    let read_repository = PostgresAttributeReadRepository::new(pool.clone());
    let mut fixtures = AttributeFixtures::new(&repository, pool.clone());

    let (active_select, option_ids) = fixtures
        .create_active_select_attribute()
        .await
        .expect("Failed to create active select attribute");
    let draft_text = fixtures
        .create_attribute()
        .await
        .expect("Failed to create draft attribute");
    let archived_text = fixtures
        .create_active_text_attribute()
        .await
        .expect("Failed to create attribute to archive");

    // Archive one attribute through the domain + repository.
    let mut archived = repository
        .find_by_id(archived_text.id())
        .await
        .expect("Failed to load attribute to archive")
        .expect("Attribute should exist");
    let expected_updated_at = archived.updated_at();
    archived
        .archive(chrono::Utc::now())
        .expect("Failed to archive attribute");
    repository
        .update(archived, expected_updated_at)
        .await
        .expect("Failed to store archived attribute");

    // Deactivate the middle option of the active select attribute.
    let inactive_option_id = option_ids[1];
    let mut connection = pool.get().await.expect("Failed to get connection");
    sql_query("UPDATE attribute_options SET is_active = false WHERE id = $1")
        .bind::<sql_types::Uuid, _>(inactive_option_id.value())
        .execute(&mut connection)
        .await
        .expect("Failed to deactivate option");
    drop(connection);

    let requested = vec![
        active_select.id(),
        draft_text.id(),
        archived_text.id(),
        AttributeId::new(),
    ];

    let active_details = read_repository
        .find_active_details_by_ids(&requested)
        .await
        .expect("Failed to load active attribute details");

    let details = active_details
        .get(&active_select.id())
        .expect("Active attribute should be returned");
    assert_eq!(details.options.len(), 2);
    assert_eq!(details.options[0].id, option_ids[0]);
    assert_eq!(details.options[1].id, option_ids[2]);

    assert!(
        !active_details.contains_key(&draft_text.id()),
        "Draft attributes must not be exposed through the storefront contract"
    );
    assert!(
        !active_details.contains_key(&archived_text.id()),
        "Archived attributes must not be exposed through the storefront contract"
    );
    assert_eq!(active_details.len(), 1);

    // The historical contract is unchanged: it still returns the draft
    // attribute and all options, including inactive ones. The two
    // contracts are deliberately separate.
    let historical_details = read_repository
        .find_details_by_ids(&requested)
        .await
        .expect("Failed to load historical attribute details");

    assert!(historical_details.contains_key(&draft_text.id()));
    assert!(historical_details.contains_key(&archived_text.id()));
    let historical_select = historical_details
        .get(&active_select.id())
        .expect("Historical contract should return the select attribute");
    assert_eq!(historical_select.options.len(), 3);

    fixtures
        .cleanup()
        .await
        .expect("Failed to cleanup test attributes");
}

#[tokio::test]
async fn should_return_empty_for_empty_batch() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let read_repository = PostgresAttributeReadRepository::new(pool);

    let details = read_repository
        .find_active_details_by_ids(&[])
        .await
        .expect("Failed to load active attribute details");

    assert!(details.is_empty());
}

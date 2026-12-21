use byjens_shop::{
    features::attribute::{
        application::{dtos::AttributeListFilter, ports::AttributeReadRepository},
        domain::{AttributeDataType, AttributeStatus},
        infrastructure::persistence::{
            PostgresAttributeReadRepository, PostgresAttributeRepository,
        },
    },
    shared::pagination::Pagination,
};

use crate::common::{database, fixtures::AttributeFixtures};

#[tokio::test]
async fn should_list_attributes_filtered_by_status_and_data_type() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let repository = PostgresAttributeRepository::new(pool.clone());
    let read_repository = PostgresAttributeReadRepository::new(pool.clone());
    let mut fixtures = AttributeFixtures::new(&repository, pool);

    let draft = fixtures
        .create_attribute()
        .await
        .expect("Failed to create draft attribute");

    let (select_attribute, _option_ids) = fixtures
        .create_active_select_attribute()
        .await
        .expect("Failed to create select attribute");

    let active_selects = read_repository
        .list(AttributeListFilter {
            search: None,
            status: Some(AttributeStatus::Active),
            data_type: Some(AttributeDataType::Select),
            pagination: Pagination::new(Some(1), Some(100)),
        })
        .await
        .expect("Failed to list attributes");

    let found = active_selects
        .items
        .iter()
        .find(|item| item.id == select_attribute.id())
        .expect("Active select attribute should be listed");

    assert_eq!(found.code, select_attribute.code().as_str());
    assert_eq!(found.data_type, AttributeDataType::Select);
    assert_eq!(found.status, AttributeStatus::Active);
    assert_eq!(found.options_count, 3);
    assert_eq!(found.active_options_count, 3);

    let draft_texts = read_repository
        .list(AttributeListFilter {
            search: None,
            status: Some(AttributeStatus::Draft),
            data_type: Some(AttributeDataType::Text),
            pagination: Pagination::new(Some(1), Some(100)),
        })
        .await
        .expect("Failed to list draft attributes");

    assert!(
        draft_texts.items.iter().any(|item| item.id == draft.id()),
        "Draft text attribute should be listed"
    );

    fixtures
        .cleanup()
        .await
        .expect("Failed to cleanup test attributes");
}

#[tokio::test]
async fn should_find_attributes_by_searching_code() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let repository = PostgresAttributeRepository::new(pool.clone());
    let read_repository = PostgresAttributeReadRepository::new(pool.clone());
    let mut fixtures = AttributeFixtures::new(&repository, pool);

    let (select_attribute, _option_ids) = fixtures
        .create_active_select_attribute()
        .await
        .expect("Failed to create select attribute");

    let result = read_repository
        .list(AttributeListFilter {
            search: Some(select_attribute.code().as_str().to_owned()),
            status: None,
            data_type: None,
            pagination: Pagination::new(Some(1), Some(100)),
        })
        .await
        .expect("Failed to list attributes");

    assert!(
        result
            .items
            .iter()
            .any(|item| item.id == select_attribute.id()),
        "Attribute should be found by searching its code"
    );

    fixtures
        .cleanup()
        .await
        .expect("Failed to cleanup test attributes");
}

#[tokio::test]
async fn should_paginate_attributes() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let repository = PostgresAttributeRepository::new(pool.clone());
    let read_repository = PostgresAttributeReadRepository::new(pool.clone());
    let mut fixtures = AttributeFixtures::new(&repository, pool);

    fixtures
        .create_active_text_attribute()
        .await
        .expect("Failed to create text attribute");

    fixtures
        .create_active_select_attribute()
        .await
        .expect("Failed to create select attribute");

    let result = read_repository
        .list(AttributeListFilter {
            search: None,
            status: None,
            data_type: None,
            pagination: Pagination::new(Some(1), Some(1)),
        })
        .await
        .expect("Failed to list attributes");

    assert_eq!(result.page, 1);
    assert_eq!(result.per_page, 1);
    assert_eq!(result.items.len(), 1);
    assert!(result.total >= 2);

    fixtures
        .cleanup()
        .await
        .expect("Failed to cleanup test attributes");
}

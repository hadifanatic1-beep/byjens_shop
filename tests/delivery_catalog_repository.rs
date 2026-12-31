mod common;

use std::sync::Arc;

use chrono::Utc;
use diesel::prelude::*;
use diesel_async::RunQueryDsl;
use uuid::Uuid;

use byjens_shop::{
    features::delivery::{
        application::{DeliveryCatalogRepository, GetDeliveryQuotes},
        domain::{DeliveryAddress, DeliveryCoverageRule, DeliveryMethod},
        infrastructure::PostgresDeliveryCatalogRepository,
    },
    schema::delivery_methods,
};

use crate::common::database;

#[tokio::test]
async fn quote_uses_the_most_specific_active_coverage_rule() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");
    let repository = Arc::new(PostgresDeliveryCatalogRepository::new(pool.clone()));
    let method_code = format!("ci-{}", &Uuid::new_v4().simple().to_string()[..16]);
    let now = Utc::now();

    let method = DeliveryMethod::new(
        method_code,
        "CI courier",
        1_750,
        "USD",
        1,
        2,
        true,
        now,
    )
    .expect("valid delivery method");
    repository
        .insert_method(method.clone())
        .await
        .expect("Failed to insert delivery method");

    let country_rule = DeliveryCoverageRule::new(
        method.id(),
        "US",
        None,
        None,
        None,
        0,
        true,
        now,
    )
    .expect("valid country rule");
    let city_rule = DeliveryCoverageRule::new(
        method.id(),
        "US",
        Some("California".to_owned()),
        Some("San Francisco".to_owned()),
        None,
        0,
        true,
        now,
    )
    .expect("valid city rule");

    repository
        .insert_coverage_rule(country_rule)
        .await
        .expect("Failed to insert country rule");
    repository
        .insert_coverage_rule(city_rule.clone())
        .await
        .expect("Failed to insert city rule");

    let address = DeliveryAddress::new(
        Uuid::new_v4(),
        None,
        "Jane Doe",
        "+15550100",
        "US",
        Some("California".to_owned()),
        "San Francisco",
        Some("94105".to_owned()),
        "1 Market Street",
        None,
        None,
        None,
        false,
        now,
    )
    .expect("valid destination");

    let use_case = GetDeliveryQuotes::new(repository.clone());
    let quotes = use_case
        .execute(&address)
        .await
        .expect("Failed to calculate delivery quotes");

    assert_eq!(quotes.len(), 1);
    assert_eq!(quotes[0].delivery_method_id(), method.id());
    assert_eq!(quotes[0].coverage_rule_id(), city_rule.id());
    assert_eq!(quotes[0].fee_minor(), 1_750);
    assert_eq!(quotes[0].currency(), "USD");
    assert_eq!(quotes[0].min_delivery_days(), 1);
    assert_eq!(quotes[0].max_delivery_days(), 2);

    let mut connection = pool.get().await.expect("Failed to get test connection");
    diesel::delete(delivery_methods::table.filter(delivery_methods::id.eq(method.id())))
        .execute(&mut connection)
        .await
        .expect("Failed to cleanup delivery method");
}

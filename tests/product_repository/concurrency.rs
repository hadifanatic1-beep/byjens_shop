//! Deterministic concurrency proofs for the transactional
//! revalidation in product creation (§1 product-type lock, §2
//! attribute lifecycle): a raw transaction holds the row lock
//! first, the insert must demonstrably wait, and after the
//! blocker commits a status change the insert must observe it
//! and fail — never commit against the stale configuration.

use std::time::Duration;

use chrono::Utc;
use diesel::{sql_query, sql_types};
use diesel_async::RunQueryDsl;
use uuid::Uuid;

use byjens_shop::features::{
    attribute::infrastructure::persistence::PostgresAttributeRepository,
    product::{
        application::ports::{ProductRepository, ProductRepositoryError},
        domain::{Product, ProductAttributeValue, ProductId},
        infrastructure::persistence::PostgresProductRepository,
    },
};

use crate::common::{database, fixtures::ProductFixtures};

fn second_product(
    product_type_id: byjens_shop::shared::kernel::ProductTypeId,
    value: ProductAttributeValue,
) -> Product {
    let unique_id = Uuid::new_v4().simple().to_string();

    let mut product = Product::create(
        ProductId::new(),
        format!("محصول آزمایشی {unique_id}"),
        format!("Test Product {unique_id}"),
        format!("test-product-{unique_id}"),
        None,
        product_type_id,
        Utc::now(),
    )
    .expect("product creates");

    product
        .add_attribute_value(value)
        .expect("attribute value attaches");

    product
}

#[tokio::test]
async fn insert_waits_on_product_type_lock_and_rejects_archived_type() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let product_repository = PostgresProductRepository::new(pool.clone());
    let attribute_repository = PostgresAttributeRepository::new(pool.clone());
    let mut fixtures =
        ProductFixtures::new(&product_repository, &attribute_repository, pool.clone());

    let attribute = fixtures
        .create_text_attribute()
        .await
        .expect("active text attribute creates");
    let value = ProductAttributeValue::with_value(attribute.id(), "متن آزمایشی")
        .expect("text value builds");

    let existing = fixtures
        .create_product_with_values(vec![value.clone()])
        .await
        .expect("fixture product creates");
    let product_type_id = existing.product_type_id();

    // Hold the product type row lock and archive the type inside
    // the transaction (uncommitted until the insert is observed
    // waiting).
    let mut blocker = pool.get().await.expect("blocker connection");
    sql_query("BEGIN")
        .execute(&mut blocker)
        .await
        .expect("blocker begins");
    sql_query("SELECT id FROM product_types WHERE id = $1 FOR UPDATE")
        .bind::<sql_types::Uuid, _>(product_type_id.value())
        .execute(&mut blocker)
        .await
        .expect("product type row locked");
    sql_query("UPDATE product_types SET status = 'archived' WHERE id = $1")
        .bind::<sql_types::Uuid, _>(product_type_id.value())
        .execute(&mut blocker)
        .await
        .expect("product type archived in blocker transaction");

    let candidate = second_product(product_type_id, value.clone());
    let insert_repository = product_repository.clone();
    let insert_handle = tokio::spawn(async move { insert_repository.insert(candidate).await });

    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(
        !insert_handle.is_finished(),
        "product insert must wait on the product type row lock"
    );

    sql_query("COMMIT")
        .execute(&mut blocker)
        .await
        .expect("blocker commits");

    let result = insert_handle.await.expect("insert task completes");
    assert!(
        matches!(result, Err(ProductRepositoryError::ProductTypeNotActive)),
        "insert against an archived type must fail under the lock, got: {result:?}"
    );

    // With the type active again, the same insert proceeds.
    let mut connection = pool.get().await.expect("raw connection");
    sql_query("UPDATE product_types SET status = 'active' WHERE id = $1")
        .bind::<sql_types::Uuid, _>(product_type_id.value())
        .execute(&mut connection)
        .await
        .expect("product type restored to active");
    drop(connection);

    let retry = second_product(product_type_id, value);
    let retry_id = retry.id();
    product_repository
        .insert(retry)
        .await
        .expect("insert succeeds once the type is active again");

    product_repository
        .delete(retry_id)
        .await
        .expect("retry product deletes");

    fixtures.cleanup().await.expect("cleanup");
}

#[tokio::test]
async fn insert_waits_on_attribute_lock_and_rejects_archived_attribute() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let product_repository = PostgresProductRepository::new(pool.clone());
    let attribute_repository = PostgresAttributeRepository::new(pool.clone());
    let mut fixtures =
        ProductFixtures::new(&product_repository, &attribute_repository, pool.clone());

    let attribute = fixtures
        .create_text_attribute()
        .await
        .expect("active text attribute creates");
    let value = ProductAttributeValue::with_value(attribute.id(), "متن آزمایشی")
        .expect("text value builds");

    let existing = fixtures
        .create_product_with_values(vec![value.clone()])
        .await
        .expect("fixture product creates");
    let product_type_id = existing.product_type_id();

    let mut blocker = pool.get().await.expect("blocker connection");
    sql_query("BEGIN")
        .execute(&mut blocker)
        .await
        .expect("blocker begins");
    sql_query("SELECT id FROM attributes WHERE id = $1 FOR UPDATE")
        .bind::<sql_types::Uuid, _>(attribute.id().value())
        .execute(&mut blocker)
        .await
        .expect("attribute row locked");
    sql_query("UPDATE attributes SET status = 'archived' WHERE id = $1")
        .bind::<sql_types::Uuid, _>(attribute.id().value())
        .execute(&mut blocker)
        .await
        .expect("attribute archived in blocker transaction");

    let candidate = second_product(product_type_id, value);
    let insert_repository = product_repository.clone();
    let insert_handle = tokio::spawn(async move { insert_repository.insert(candidate).await });

    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(
        !insert_handle.is_finished(),
        "product insert must wait on the attribute row lock"
    );

    sql_query("COMMIT")
        .execute(&mut blocker)
        .await
        .expect("blocker commits");

    let result = insert_handle.await.expect("insert task completes");
    assert!(
        matches!(result, Err(ProductRepositoryError::AttributeNotActive)),
        "insert referencing an archived attribute must fail under the lock, got: {result:?}"
    );

    fixtures.cleanup().await.expect("cleanup");
}

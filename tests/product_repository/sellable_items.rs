use diesel::{QueryableByName, sql_query, sql_types};
use diesel_async::RunQueryDsl;
use uuid::Uuid;

use byjens_shop::{
    features::{
        attribute::infrastructure::persistence::PostgresAttributeRepository,
        product::{
            application::ports::ProductRepository,
            infrastructure::persistence::PostgresProductRepository,
        },
    },
    shared::database::DbPool,
};

use crate::common::{database, fixtures::ProductFixtures};

#[derive(QueryableByName)]
struct CountRow {
    #[diesel(sql_type = sql_types::BigInt)]
    count: i64,
}

#[derive(QueryableByName)]
struct SellableItemIdRow {
    #[diesel(sql_type = sql_types::Uuid)]
    id: Uuid,
}

async fn lifecycle_event_count(
    pool: &DbPool,
    reference: Uuid,
    revision: i16,
    event_type: &str,
) -> i64 {
    let mut connection = pool.get().await.expect("connection");
    sql_query(
        "SELECT count(*)::BIGINT AS count FROM product_sellable_item_outbox
         WHERE subject_id = $1 AND subject_revision = $2 AND event_type = $3",
    )
    .bind::<sql_types::Uuid, _>(reference)
    .bind::<sql_types::SmallInt, _>(revision)
    .bind::<sql_types::Text, _>(event_type)
    .get_result::<CountRow>(&mut connection)
    .await
    .expect("lifecycle event count reads")
    .count
}

async fn product_level_item_count(pool: &DbPool, product_id: Uuid) -> i64 {
    let mut connection = pool.get().await.expect("connection");
    sql_query("SELECT count(*)::BIGINT AS count FROM sellable_items WHERE product_id = $1")
        .bind::<sql_types::Uuid, _>(product_id)
        .get_result::<CountRow>(&mut connection)
        .await
        .expect("product-level item count reads")
        .count
}

async fn product_level_item_id(pool: &DbPool, product_id: Uuid) -> Option<Uuid> {
    let mut connection = pool.get().await.expect("connection");
    sql_query("SELECT id FROM sellable_items WHERE product_id = $1")
        .bind::<sql_types::Uuid, _>(product_id)
        .get_result::<SellableItemIdRow>(&mut connection)
        .await
        .ok()
        .map(|row| row.id)
}

#[tokio::test]
async fn simple_product_creation_creates_exactly_one_product_level_sellable_item() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let product_repository = PostgresProductRepository::new(pool.clone());
    let attribute_repository = PostgresAttributeRepository::new(pool.clone());

    let mut fixtures =
        ProductFixtures::new(&product_repository, &attribute_repository, pool.clone());

    let product = fixtures
        .create_product()
        .await
        .expect("Failed to create product");

    assert_eq!(
        product_level_item_count(&pool, product.id().value()).await,
        1,
        "a Simple product must own exactly one product-level sellable item"
    );
    let sellable_id = product_level_item_id(&pool, product.id().value())
        .await
        .expect("product-level identity exists");
    assert_eq!(
        lifecycle_event_count(&pool, sellable_id, 1, "sellable_item.registered").await,
        1,
        "product creation and registration event commit together"
    );

    fixtures
        .cleanup()
        .await
        .expect("Failed to cleanup test products");
}

#[tokio::test]
async fn product_update_preserves_sellable_item_identity() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let product_repository = PostgresProductRepository::new(pool.clone());
    let attribute_repository = PostgresAttributeRepository::new(pool.clone());

    let mut fixtures =
        ProductFixtures::new(&product_repository, &attribute_repository, pool.clone());

    let product = fixtures
        .create_product()
        .await
        .expect("Failed to create product");

    let item_id_before = product_level_item_id(&pool, product.id().value())
        .await
        .expect("product-level sellable item exists");

    let mut updated = product.clone();
    updated
        .change_title_en("Updated Title For Sellable Item Test")
        .expect("Invalid English title");

    product_repository
        .update(updated, &[])
        .await
        .expect("product update succeeds");

    assert_eq!(
        product_level_item_count(&pool, product.id().value()).await,
        1,
        "still exactly one product-level sellable item after update"
    );
    assert_eq!(
        product_level_item_id(&pool, product.id().value()).await,
        Some(item_id_before),
        "updates must preserve stable sellable item identity"
    );

    fixtures
        .cleanup()
        .await
        .expect("Failed to cleanup test products");
}

#[tokio::test]
async fn product_delete_removes_its_sellable_item() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let product_repository = PostgresProductRepository::new(pool.clone());
    let attribute_repository = PostgresAttributeRepository::new(pool.clone());

    let mut fixtures =
        ProductFixtures::new(&product_repository, &attribute_repository, pool.clone());

    let product = fixtures
        .create_product()
        .await
        .expect("Failed to create product");

    let sellable_id = product_level_item_id(&pool, product.id().value())
        .await
        .expect("product-level identity exists");
    assert_eq!(
        product_level_item_count(&pool, product.id().value()).await,
        1
    );

    product_repository
        .delete(product.id())
        .await
        .expect("product delete succeeds");

    assert_eq!(
        product_level_item_count(&pool, product.id().value()).await,
        0,
        "deleting a product must cascade to its sellable item"
    );
    assert_eq!(
        lifecycle_event_count(&pool, sellable_id, 2, "sellable_item.retired").await,
        1,
        "retirement survives the sellable identity cascade"
    );

    fixtures
        .cleanup()
        .await
        .expect("Failed to cleanup test products");
}

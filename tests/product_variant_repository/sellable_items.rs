use diesel::{QueryableByName, sql_query, sql_types};
use diesel_async::RunQueryDsl;
use uuid::Uuid;

use byjens_shop::{
    features::product::application::ports::ProductVariantRepository, shared::database::DbPool,
};

use crate::{common::database, product_variant_repository::world::VariantWorld};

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

async fn variant_level_item_count(pool: &DbPool, variant_id: Uuid) -> i64 {
    let mut connection = pool.get().await.expect("connection");
    sql_query("SELECT count(*)::BIGINT AS count FROM sellable_items WHERE product_variant_id = $1")
        .bind::<sql_types::Uuid, _>(variant_id)
        .get_result::<CountRow>(&mut connection)
        .await
        .expect("variant-level item count reads")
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

async fn variant_level_item_id(pool: &DbPool, variant_id: Uuid) -> Option<Uuid> {
    let mut connection = pool.get().await.expect("connection");
    sql_query("SELECT id FROM sellable_items WHERE product_variant_id = $1")
        .bind::<sql_types::Uuid, _>(variant_id)
        .get_result::<SellableItemIdRow>(&mut connection)
        .await
        .ok()
        .map(|row| row.id)
}

#[tokio::test]
async fn first_variant_creation_replaces_product_level_sellable_item() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let mut world = VariantWorld::new(pool.clone());
    let (color, options) = world.create_select_attribute().await.expect("attribute");
    let product_type = world
        .create_product_type(&[color.id()], &[], true)
        .await
        .expect("product type");
    let product = world
        .create_product(product_type.id(), None)
        .await
        .expect("product");

    assert_eq!(
        product_level_item_count(&pool, product.id().value()).await,
        1,
        "Simple product starts with one product-level item"
    );

    let product_sellable_id = product_level_item_id(&pool, product.id().value())
        .await
        .expect("Simple product identity exists");
    let repository = world.variant_repository();
    let variant = VariantWorld::variant(product.id(), vec![(color.id(), options[0])], None, 100, 0)
        .expect("variant");

    repository
        .insert(variant.clone())
        .await
        .expect("insert variant");

    assert_eq!(
        product_level_item_count(&pool, product.id().value()).await,
        0,
        "Variable product must not keep a product-level item"
    );
    assert_eq!(
        variant_level_item_count(&pool, variant.id().value()).await,
        1,
        "the variant must own exactly one variant-level item"
    );
    let variant_sellable_id = variant_level_item_id(&pool, variant.id().value())
        .await
        .expect("variant identity exists");
    assert_eq!(
        lifecycle_event_count(&pool, product_sellable_id, 2, "sellable_item.retired").await,
        1,
        "first variant retires the former product identity"
    );
    assert_eq!(
        lifecycle_event_count(&pool, variant_sellable_id, 1, "sellable_item.registered").await,
        1,
        "variant registration is recorded in the same transaction"
    );

    world.cleanup().await.expect("cleanup");
}

#[tokio::test]
async fn each_variant_gets_its_own_sellable_item() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let mut world = VariantWorld::new(pool.clone());
    let (color, options) = world.create_select_attribute().await.expect("attribute");
    let product_type = world
        .create_product_type(&[color.id()], &[], true)
        .await
        .expect("product type");
    let product = world
        .create_product(product_type.id(), None)
        .await
        .expect("product");

    let repository = world.variant_repository();

    let first = VariantWorld::variant(product.id(), vec![(color.id(), options[0])], None, 100, 0)
        .expect("first variant");
    let second = VariantWorld::variant(product.id(), vec![(color.id(), options[1])], None, 100, 0)
        .expect("second variant");

    repository
        .insert(first.clone())
        .await
        .expect("insert first");
    repository
        .insert(second.clone())
        .await
        .expect("insert second");

    let first_item = variant_level_item_id(&pool, first.id().value())
        .await
        .expect("first variant item exists");
    let second_item = variant_level_item_id(&pool, second.id().value())
        .await
        .expect("second variant item exists");

    assert_ne!(
        first_item, second_item,
        "different variants must never share a sellable item"
    );
    assert_eq!(
        product_level_item_count(&pool, product.id().value()).await,
        0
    );

    world.cleanup().await.expect("cleanup");
}

#[tokio::test]
async fn deleting_last_variant_recreates_product_level_sellable_item() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let mut world = VariantWorld::new(pool.clone());
    let (color, options) = world.create_select_attribute().await.expect("attribute");
    let product_type = world
        .create_product_type(&[color.id()], &[], true)
        .await
        .expect("product type");
    let product = world
        .create_product(product_type.id(), None)
        .await
        .expect("product");

    let original_product_item = product_level_item_id(&pool, product.id().value())
        .await
        .expect("Simple product item exists at creation");

    let repository = world.variant_repository();

    let first = VariantWorld::variant(product.id(), vec![(color.id(), options[0])], None, 100, 0)
        .expect("first variant");
    let second = VariantWorld::variant(product.id(), vec![(color.id(), options[1])], None, 100, 0)
        .expect("second variant");

    repository
        .insert(first.clone())
        .await
        .expect("insert first");
    repository
        .insert(second.clone())
        .await
        .expect("insert second");

    // Deleting one of two variants keeps the product Variable:
    // no product-level item, the other variant keeps its item.
    repository
        .delete(product.id(), first.id())
        .await
        .expect("delete first variant");

    assert_eq!(
        product_level_item_count(&pool, product.id().value()).await,
        0,
        "still Variable: no product-level item"
    );
    assert_eq!(
        variant_level_item_count(&pool, second.id().value()).await,
        1,
        "remaining variant keeps its item"
    );
    assert_eq!(
        variant_level_item_count(&pool, first.id().value()).await,
        0,
        "deleted variant's item cascaded away"
    );

    // Deleting the last variant returns the product to Simple
    // with a fresh product-level item.
    repository
        .delete(product.id(), second.id())
        .await
        .expect("delete second variant");

    assert_eq!(
        product_level_item_count(&pool, product.id().value()).await,
        1,
        "Simple again: exactly one product-level item"
    );
    assert_eq!(
        variant_level_item_count(&pool, second.id().value()).await,
        0
    );

    let recreated = product_level_item_id(&pool, product.id().value())
        .await
        .expect("recreated product-level item exists");
    assert_ne!(
        recreated, original_product_item,
        "returning to Simple creates a new product-level identity \
         (the original was removed when the product became Variable)"
    );

    world.cleanup().await.expect("cleanup");
}

#[tokio::test]
async fn variant_update_preserves_sellable_item_identity() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let mut world = VariantWorld::new(pool.clone());
    let (color, options) = world.create_select_attribute().await.expect("attribute");
    let product_type = world
        .create_product_type(&[color.id()], &[], true)
        .await
        .expect("product type");
    let product = world
        .create_product(product_type.id(), None)
        .await
        .expect("product");

    let repository = world.variant_repository();
    let variant = VariantWorld::variant(product.id(), vec![(color.id(), options[0])], None, 100, 0)
        .expect("variant");

    repository
        .insert(variant.clone())
        .await
        .expect("insert variant");

    let item_before = variant_level_item_id(&pool, variant.id().value())
        .await
        .expect("variant item exists");

    let mut updated = variant.clone();
    updated.change_price(250).expect("valid price");

    repository.update(updated).await.expect("update variant");

    assert_eq!(
        variant_level_item_id(&pool, variant.id().value()).await,
        Some(item_before),
        "variant updates must preserve stable sellable item identity"
    );
    assert_eq!(
        variant_level_item_count(&pool, variant.id().value()).await,
        1
    );

    world.cleanup().await.expect("cleanup");
}

#[tokio::test]
async fn concurrent_first_variant_creates_leave_valid_sellable_cardinality() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let mut world = VariantWorld::new(pool.clone());
    let (color, options) = world.create_select_attribute().await.expect("attribute");
    let product_type = world
        .create_product_type(&[color.id()], &[], true)
        .await
        .expect("product type");
    let product = world
        .create_product(product_type.id(), None)
        .await
        .expect("product");

    let first_repo = world.variant_repository();
    let second_repo = world.variant_repository();

    let first = VariantWorld::variant(product.id(), vec![(color.id(), options[0])], None, 100, 0)
        .expect("first variant");
    let second = VariantWorld::variant(product.id(), vec![(color.id(), options[1])], None, 100, 0)
        .expect("second variant");

    let first_id = first.id();
    let second_id = second.id();

    let (first_result, second_result) =
        tokio::join!(first_repo.insert(first), second_repo.insert(second));

    first_result.expect("first concurrent create should succeed");
    second_result.expect("second concurrent create should succeed");

    assert_eq!(
        product_level_item_count(&pool, product.id().value()).await,
        0,
        "concurrent first creates must not leave a product-level item behind"
    );
    assert_eq!(
        variant_level_item_count(&pool, first_id.value()).await,
        1,
        "first variant owns exactly one item"
    );
    assert_eq!(
        variant_level_item_count(&pool, second_id.value()).await,
        1,
        "second variant owns exactly one item"
    );

    let first_item = variant_level_item_id(&pool, first_id.value())
        .await
        .expect("first variant item exists");
    let second_item = variant_level_item_id(&pool, second_id.value())
        .await
        .expect("second variant item exists");
    assert_ne!(first_item, second_item, "items are never shared");

    world.cleanup().await.expect("cleanup");
}

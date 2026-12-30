use diesel::{sql_query, sql_types};
use diesel_async::RunQueryDsl;

use byjens_shop::features::{
    product::{
        application::ports::{
            ProductRepository, ProductRepositoryError, ProductVariantRepository,
            ProductVariantRepositoryError,
        },
        domain::{ProductAttributeValue, ProductId, ProductVariantId},
    },
    product_type::application::ports::ProductTypeRepository,
};

use crate::{common::database, product_variant_repository::world::VariantWorld};

#[tokio::test]
async fn should_reject_variant_insert_for_draft_product_type() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let mut world = VariantWorld::new(pool.clone());
    let (color, options) = world.create_select_attribute().await.expect("attribute");
    // Product creation requires an active type (§1), so build the
    // product under an active type, then move the type back to
    // draft directly.
    let product_type = world
        .create_product_type(&[color.id()], &[], true)
        .await
        .expect("active product type");
    let product = world
        .create_product(product_type.id(), None)
        .await
        .expect("product");

    let mut connection = pool.get().await.expect("raw connection");
    sql_query("UPDATE product_types SET status = 'draft' WHERE id = $1")
        .bind::<sql_types::Uuid, _>(product_type.id().value())
        .execute(&mut connection)
        .await
        .expect("product type moved back to draft");

    let repository = world.variant_repository();
    let variant = VariantWorld::variant(product.id(), vec![(color.id(), options[0])], None, 100, 1)
        .expect("variant");

    let result = repository.insert(variant).await;

    assert!(
        matches!(
            result,
            Err(ProductVariantRepositoryError::ProductTypeNotActive)
        ),
        "expected ProductTypeNotActive, got {result:?}"
    );

    world.cleanup().await.expect("cleanup");
}

#[tokio::test]
async fn should_reject_variant_insert_for_archived_product_type() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let mut world = VariantWorld::new(pool);
    let (color, options) = world.create_select_attribute().await.expect("attribute");
    let product_type = world
        .create_product_type(&[color.id()], &[], true)
        .await
        .expect("product type");
    let product = world
        .create_product(product_type.id(), None)
        .await
        .expect("product");

    world
        .archive_product_type(product_type.id())
        .await
        .expect("archive type");

    let repository = world.variant_repository();
    let variant = VariantWorld::variant(product.id(), vec![(color.id(), options[0])], None, 100, 1)
        .expect("variant");

    let result = repository.insert(variant).await;

    assert!(
        matches!(
            result,
            Err(ProductVariantRepositoryError::ProductTypeNotActive)
        ),
        "expected ProductTypeNotActive, got {result:?}"
    );

    world.cleanup().await.expect("cleanup");
}

#[tokio::test]
async fn should_reject_variant_insert_when_combination_misses_an_axis() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let mut world = VariantWorld::new(pool);
    let (color, color_options) = world.create_select_attribute().await.expect("color");
    let (size, _size_options) = world.create_select_attribute().await.expect("size");
    let product_type = world
        .create_product_type(&[color.id(), size.id()], &[], true)
        .await
        .expect("product type");
    let product = world
        .create_product(product_type.id(), None)
        .await
        .expect("product");

    let repository = world.variant_repository();

    // Only one of the two axes selected: the in-transaction guard
    // re-read sees the axis set has moved on from this combination.
    let incomplete = VariantWorld::variant(
        product.id(),
        vec![(color.id(), color_options[0])],
        None,
        100,
        1,
    )
    .expect("incomplete variant");

    let result = repository.insert(incomplete).await;

    assert!(
        matches!(
            result,
            Err(ProductVariantRepositoryError::VariantAxesChanged)
        ),
        "expected VariantAxesChanged, got {result:?}"
    );

    world.cleanup().await.expect("cleanup");
}

#[tokio::test]
async fn should_reject_first_variant_when_product_has_axis_values() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let mut world = VariantWorld::new(pool);
    let (color, options) = world.create_select_attribute().await.expect("attribute");
    let product_type = world
        .create_product_type(&[color.id()], &[], true)
        .await
        .expect("product type");
    let product = world
        .create_product(product_type.id(), Some((color.id(), options[0])))
        .await
        .expect("product with axis value");

    let repository = world.variant_repository();
    let variant = VariantWorld::variant(product.id(), vec![(color.id(), options[1])], None, 100, 1)
        .expect("variant");

    let result = repository.insert(variant).await;

    assert!(
        matches!(
            result,
            Err(ProductVariantRepositoryError::ProductHasAxisValues)
        ),
        "expected ProductHasAxisValues, got {result:?}"
    );

    // Removing the product-level axis value (still Simple) unblocks
    // the first variant.
    let product_id = product.id();

    let mut product = product.clone();
    product
        .remove_attribute_value(color.id())
        .expect("axis value present");

    world
        .product_repository
        .update(product, &[color.id()])
        .await
        .expect("remove axis value in Simple mode");

    let variant = VariantWorld::variant(product_id, vec![(color.id(), options[1])], None, 100, 1)
        .expect("variant");

    repository
        .insert(variant)
        .await
        .expect("insert after clearing axis values");

    world.cleanup().await.expect("cleanup");
}

#[tokio::test]
async fn should_lock_product_price_stock_currency_while_variable() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let mut world = VariantWorld::new(pool);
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
    let variant = VariantWorld::variant(product.id(), vec![(color.id(), options[0])], None, 100, 1)
        .expect("variant");

    repository.insert(variant).await.expect("insert variant");

    // Price change is rejected under the product lock.
    let mut repriced = product.clone();
    repriced
        .change_price(999, product.currency().to_owned())
        .expect("valid price");

    let result = world
        .product_repository
        .update(repriced, &[color.id()])
        .await;

    assert!(
        matches!(result, Err(ProductRepositoryError::ProductIsVariable)),
        "expected ProductIsVariable for price, got {result:?}"
    );

    // Stock change is rejected too.
    let mut restocked = product.clone();
    restocked.change_stock_quantity(42).expect("valid stock");

    let result = world
        .product_repository
        .update(restocked, &[color.id()])
        .await;

    assert!(
        matches!(result, Err(ProductRepositoryError::ProductIsVariable)),
        "expected ProductIsVariable for stock, got {result:?}"
    );

    // Currency change is rejected as well.
    let mut recurrency = product.clone();
    recurrency
        .change_price(product.price_minor(), "EUR".to_owned())
        .expect("valid price");

    let result = world
        .product_repository
        .update(recurrency, &[color.id()])
        .await;

    assert!(
        matches!(result, Err(ProductRepositoryError::ProductIsVariable)),
        "expected ProductIsVariable for currency, got {result:?}"
    );

    // Non-pricing changes still work while Variable.
    let mut retitled = product.clone();
    retitled
        .change_title_en("Still Variable")
        .expect("valid title");

    world
        .product_repository
        .update(retitled, &[color.id()])
        .await
        .expect("title update allowed while Variable");

    world.cleanup().await.expect("cleanup");
}

#[tokio::test]
async fn should_reject_product_level_axis_values_while_variable() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let mut world = VariantWorld::new(pool);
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
    let variant = VariantWorld::variant(product.id(), vec![(color.id(), options[0])], None, 100, 1)
        .expect("variant");

    repository.insert(variant).await.expect("insert variant");

    let mut with_axis_value = product.clone();
    with_axis_value.set_attribute_value(ProductAttributeValue::with_option(color.id(), options[1]));

    let result = world
        .product_repository
        .update(with_axis_value, &[color.id()])
        .await;

    assert!(
        matches!(result, Err(ProductRepositoryError::ProductIsVariable)),
        "expected ProductIsVariable, got {result:?}"
    );

    world.cleanup().await.expect("cleanup");
}

#[tokio::test]
async fn should_block_axis_changes_while_variants_exist() {
    use byjens_shop::features::product_type::application::ports::ProductTypeRepositoryError;

    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let mut world = VariantWorld::new(pool);
    let (color, options) = world.create_select_attribute().await.expect("color");
    let (size, _size_options) = world.create_select_attribute().await.expect("size");
    let (material, _material_options) = world.create_select_attribute().await.expect("material");
    let product_type = world
        .create_product_type(&[color.id()], &[material.id()], true)
        .await
        .expect("product type");
    let product = world
        .create_product(product_type.id(), None)
        .await
        .expect("product");

    let repository = world.variant_repository();
    let variant = VariantWorld::variant(product.id(), vec![(color.id(), options[0])], None, 100, 1)
        .expect("variant");

    repository.insert(variant).await.expect("insert variant");

    // Attaching a new axis is blocked (D-D).
    let result = world
        .product_type_repository
        .attach_attribute(product_type.id(), size.id(), false, true)
        .await;

    assert!(
        matches!(
            result,
            Err(ProductTypeRepositoryError::ProductTypeHasVariants)
        ),
        "expected ProductTypeHasVariants on axis attach, got {result:?}"
    );

    // Detaching the existing axis is blocked too.
    let result = world
        .product_type_repository
        .detach_attribute(product_type.id(), color.id())
        .await;

    assert!(
        matches!(
            result,
            Err(ProductTypeRepositoryError::ProductTypeHasVariants)
        ),
        "expected ProductTypeHasVariants on axis detach, got {result:?}"
    );

    // Non-axis links remain editable.
    world
        .product_type_repository
        .attach_attribute(product_type.id(), size.id(), false, false)
        .await
        .expect("non-axis attach allowed");

    world
        .product_type_repository
        .detach_attribute(product_type.id(), material.id())
        .await
        .expect("non-axis detach allowed");

    // Flipping via detach+attach of the axis stays blocked at the
    // detach step.
    let result = world
        .product_type_repository
        .detach_attribute(product_type.id(), color.id())
        .await;

    assert!(
        matches!(
            result,
            Err(ProductTypeRepositoryError::ProductTypeHasVariants)
        ),
        "expected ProductTypeHasVariants on flip attempt, got {result:?}"
    );

    world.cleanup().await.expect("cleanup");
}

#[tokio::test]
async fn should_reject_attach_detach_for_archived_product_type() {
    use byjens_shop::features::product_type::application::ports::ProductTypeRepositoryError;

    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let mut world = VariantWorld::new(pool);
    let (color, _options) = world.create_select_attribute().await.expect("color");
    let (size, _size_options) = world.create_select_attribute().await.expect("size");
    let product_type = world
        .create_product_type(&[color.id()], &[], true)
        .await
        .expect("product type");

    world
        .archive_product_type(product_type.id())
        .await
        .expect("archive type");

    let attach = world
        .product_type_repository
        .attach_attribute(product_type.id(), size.id(), false, false)
        .await;

    assert!(
        matches!(attach, Err(ProductTypeRepositoryError::ProductTypeArchived)),
        "expected ProductTypeArchived on attach, got {attach:?}"
    );

    let detach = world
        .product_type_repository
        .detach_attribute(product_type.id(), color.id())
        .await;

    assert!(
        matches!(detach, Err(ProductTypeRepositoryError::ProductTypeArchived)),
        "expected ProductTypeArchived on detach, got {detach:?}"
    );

    world.cleanup().await.expect("cleanup");
}

#[tokio::test]
async fn should_allow_variant_update_and_delete_for_archived_type() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let mut world = VariantWorld::new(pool);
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
    let variant = VariantWorld::variant(product.id(), vec![(color.id(), options[0])], None, 100, 1)
        .expect("variant");

    repository
        .insert(variant.clone())
        .await
        .expect("insert variant");

    world
        .archive_product_type(product_type.id())
        .await
        .expect("archive type");

    // Updates stay allowed for an Archived type. Stock is zeroed
    // first so the delete below satisfies the stock policy.
    let mut updated = variant.clone();
    updated.change_price(777).expect("valid price");
    updated.change_stock_quantity(0).expect("valid stock");

    repository
        .update(updated)
        .await
        .expect("variant update allowed for archived type");

    // Deletes stay allowed too.
    repository
        .delete(product.id(), variant.id())
        .await
        .expect("variant delete allowed for archived type");

    world.cleanup().await.expect("cleanup");
}

#[tokio::test]
async fn should_reject_option_from_another_attribute_at_database_level() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let mut world = VariantWorld::new(pool.clone());
    let (color, _color_options) = world.create_select_attribute().await.expect("color");
    let (_size, size_options) = world.create_select_attribute().await.expect("size");
    let product_type = world
        .create_product_type(&[color.id()], &[], true)
        .await
        .expect("product type");
    let product = world
        .create_product(product_type.id(), None)
        .await
        .expect("product");

    // Bypass the application layer: insert a variant row for the
    // color axis, then an option row pairing the color attribute
    // with an option that belongs to the size attribute. The
    // composite foreign key must reject it. The variant row is
    // inserted inside an explicit transaction together with its
    // sellable item (and without the product-level item), so the
    // deferred Phase D cardinality trigger is satisfied and only
    // the composite FK under test can reject the option row.
    let variant_id = ProductVariantId::new();
    let product_id: ProductId = product.id();

    let mut connection = pool.get().await.expect("connection");

    sql_query("BEGIN")
        .execute(&mut connection)
        .await
        .expect("begin");

    sql_query(
        "INSERT INTO product_variants (id, product_id, sku, combination_key, price_minor, stock_quantity, created_at, updated_at) \
         VALUES ($1, $2, NULL, $3, 100, 1, now(), now())",
    )
    .bind::<sql_types::Uuid, _>(variant_id.value())
    .bind::<sql_types::Uuid, _>(product_id.value())
    .bind::<sql_types::Text, _>(format!("{}:{}", color.id().value(), size_options[0].value()))
    .execute(&mut connection)
    .await
    .expect("variant row insert");

    sql_query(
        "INSERT INTO sellable_items (id, product_id, product_variant_id, created_at) \
         VALUES ($1, NULL, $2, now())",
    )
    .bind::<sql_types::Uuid, _>(uuid::Uuid::new_v4())
    .bind::<sql_types::Uuid, _>(variant_id.value())
    .execute(&mut connection)
    .await
    .expect("variant sellable item insert");

    sql_query("DELETE FROM sellable_items WHERE product_id = $1")
        .bind::<sql_types::Uuid, _>(product_id.value())
        .execute(&mut connection)
        .await
        .expect("product-level sellable item delete");

    let result = sql_query(
        "INSERT INTO variant_attribute_options (variant_id, attribute_id, option_id) VALUES ($1, $2, $3)",
    )
    .bind::<sql_types::Uuid, _>(variant_id.value())
    .bind::<sql_types::Uuid, _>(color.id().value())
    .bind::<sql_types::Uuid, _>(size_options[0].value())
    .execute(&mut connection)
    .await;

    assert!(
        result.is_err(),
        "composite FK must reject an option of another attribute, got {result:?}"
    );

    // The transaction is aborted by the rejected statement; roll
    // it back explicitly so the pooled connection is clean.
    let _ = sql_query("ROLLBACK").execute(&mut connection).await;

    world.cleanup().await.expect("cleanup");
}

#[tokio::test]
async fn should_reject_first_variant_when_product_has_positive_stock() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let mut world = VariantWorld::new(pool);
    let (color, options) = world.create_select_attribute().await.expect("attribute");
    let product_type = world
        .create_product_type(&[color.id()], &[], true)
        .await
        .expect("product type");
    let product = world
        .create_product(product_type.id(), None)
        .await
        .expect("product");

    let mut stocked = product.clone();
    stocked.change_stock_quantity(5).expect("valid stock");

    world
        .product_repository
        .update(stocked, &[])
        .await
        .expect("set product stock");

    let repository = world.variant_repository();
    let variant = VariantWorld::variant(product.id(), vec![(color.id(), options[0])], None, 100, 0)
        .expect("variant");

    let result = repository.insert(variant).await;

    assert!(
        matches!(result, Err(ProductVariantRepositoryError::ProductHasStock)),
        "expected ProductHasStock, got {result:?}"
    );

    assert!(
        !repository
            .has_variants(product.id())
            .await
            .expect("has variants after rejected insert"),
        "rejected first variant must leave the product Simple"
    );

    let stored = world
        .product_repository
        .find_by_id(product.id())
        .await
        .expect("reload product")
        .expect("product should still exist");

    assert_eq!(stored.stock_quantity(), 5);

    world.cleanup().await.expect("cleanup");
}

#[tokio::test]
async fn should_allow_first_variant_when_product_stock_is_zero() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let mut world = VariantWorld::new(pool);
    let (color, options) = world.create_select_attribute().await.expect("attribute");
    let product_type = world
        .create_product_type(&[color.id()], &[], true)
        .await
        .expect("product type");
    let product = world
        .create_product(product_type.id(), None)
        .await
        .expect("product");

    let mut stocked = product.clone();
    stocked.change_stock_quantity(5).expect("valid stock");

    let (stocked, has_variants) = world
        .product_repository
        .update(stocked, &[])
        .await
        .expect("set product stock");

    assert!(!has_variants, "fixture product has no variants");

    let mut zeroed = stocked;
    zeroed.change_stock_quantity(0).expect("valid stock");

    world
        .product_repository
        .update(zeroed, &[])
        .await
        .expect("zero product stock");

    let repository = world.variant_repository();
    let variant = VariantWorld::variant(product.id(), vec![(color.id(), options[0])], None, 100, 0)
        .expect("variant");

    repository
        .insert(variant)
        .await
        .expect("first variant allowed at zero product stock");

    assert!(
        repository
            .has_variants(product.id())
            .await
            .expect("has variants after insert"),
        "product should be Variable after the first variant"
    );

    world.cleanup().await.expect("cleanup");
}

#[tokio::test]
async fn should_reject_variant_insert_when_axis_option_is_inactive() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let mut world = VariantWorld::new(pool.clone());
    let (color, options) = world.create_select_attribute().await.expect("attribute");
    let product_type = world
        .create_product_type(&[color.id()], &[], true)
        .await
        .expect("active product type");
    let product = world
        .create_product(product_type.id(), None)
        .await
        .expect("product");

    // Deactivate the option directly: variant creation must
    // revalidate lifecycle under the attribute row lock (§2) and
    // refuse the new reference.
    let mut connection = pool.get().await.expect("raw connection");
    sql_query("UPDATE attribute_options SET is_active = false WHERE id = $1")
        .bind::<sql_types::Uuid, _>(options[0].value())
        .execute(&mut connection)
        .await
        .expect("option deactivated");

    let repository = world.variant_repository();
    let variant = VariantWorld::variant(product.id(), vec![(color.id(), options[0])], None, 100, 1)
        .expect("variant");

    let result = repository.insert(variant).await;

    assert!(
        matches!(
            result,
            Err(ProductVariantRepositoryError::AttributeOptionNotActive)
        ),
        "insert referencing an inactive option must fail, got: {result:?}"
    );

    world.cleanup().await.expect("cleanup");
}

#[tokio::test]
async fn should_reject_variant_insert_when_axis_attribute_is_archived() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let mut world = VariantWorld::new(pool.clone());
    let (color, options) = world.create_select_attribute().await.expect("attribute");
    let product_type = world
        .create_product_type(&[color.id()], &[], true)
        .await
        .expect("active product type");
    let product = world
        .create_product(product_type.id(), None)
        .await
        .expect("product");

    let mut connection = pool.get().await.expect("raw connection");
    sql_query("UPDATE attributes SET status = 'archived' WHERE id = $1")
        .bind::<sql_types::Uuid, _>(color.id().value())
        .execute(&mut connection)
        .await
        .expect("attribute archived");

    let repository = world.variant_repository();
    let variant = VariantWorld::variant(product.id(), vec![(color.id(), options[0])], None, 100, 1)
        .expect("variant");

    let result = repository.insert(variant).await;

    assert!(
        matches!(
            result,
            Err(ProductVariantRepositoryError::AttributeNotActive)
        ),
        "insert referencing an archived attribute must fail, got: {result:?}"
    );

    world.cleanup().await.expect("cleanup");
}

#[tokio::test]
async fn variant_insert_and_axis_attach_work_on_a_single_connection_pool() {
    // §5: with a pool of one connection, any nested pool checkout
    // inside the transaction (the removed guard callbacks) would
    // deadlock. Completing proves all checks now run on the
    // transaction's own connection.
    let database_url = std::env::var("TEST_DATABASE_URL").expect("TEST_DATABASE_URL is set");
    let pool = byjens_shop::shared::database::create_pool_with_max_size(&database_url, 1)
        .expect("single-connection pool builds");

    let mut world = VariantWorld::new(pool);
    let (color, options) = world.create_select_attribute().await.expect("attribute");
    // create_product_type attaches the axis attribute (the former
    // product_type guard path) over the single-connection pool.
    let product_type = world
        .create_product_type(&[color.id()], &[], true)
        .await
        .expect("active product type");
    let product = world
        .create_product(product_type.id(), None)
        .await
        .expect("product");

    let repository = world.variant_repository();
    let variant = VariantWorld::variant(product.id(), vec![(color.id(), options[0])], None, 100, 1)
        .expect("variant");

    let result = tokio::time::timeout(
        std::time::Duration::from_secs(15),
        repository.insert(variant),
    )
    .await
    .expect("variant insert must not deadlock on a pool of one");

    result.expect("variant insert succeeds on a pool of one");

    world.cleanup().await.expect("cleanup");
}

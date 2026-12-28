use std::sync::Arc;

use byjens_shop::features::product::application::ports::{
    ProductRepository, ProductVariantRepository, ProductVariantRepositoryError,
};

use crate::{common::database, product_variant_repository::world::VariantWorld};

#[tokio::test]
async fn should_insert_find_and_list_variant() {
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
    let variant = VariantWorld::variant(
        product.id(),
        vec![(color.id(), options[0])],
        Some("VAR-1".to_owned()),
        12_900,
        7,
    )
    .expect("variant");

    repository
        .insert(variant.clone(), Arc::clone(&world.type_catalog))
        .await
        .expect("insert variant");

    let found = repository
        .find_by_id(product.id(), variant.id())
        .await
        .expect("find variant")
        .expect("variant should exist");

    assert_eq!(found.id(), variant.id());
    assert_eq!(found.product_id(), product.id());
    assert_eq!(found.sku(), Some("VAR-1"));
    assert_eq!(found.price_minor(), 12_900);
    assert_eq!(found.stock_quantity(), 7);
    assert_eq!(found.combination().len(), 1);
    assert_eq!(found.combination()[0].attribute_id, color.id());
    assert_eq!(found.combination()[0].option_id, options[0]);

    let listed = repository
        .list_by_product(product.id())
        .await
        .expect("list variants");
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].id(), variant.id());

    assert!(
        repository
            .has_variants(product.id())
            .await
            .expect("has variants"),
        "product should report variants"
    );
    assert!(
        repository
            .has_variants_for_product_type(product_type.id())
            .await
            .expect("has variants for type"),
        "type should report variants"
    );

    // A variant of another product is not visible under this product.
    let other_product = world
        .create_product(product_type.id(), None)
        .await
        .expect("other product");

    assert!(
        repository
            .find_by_id(other_product.id(), variant.id())
            .await
            .expect("find under wrong product")
            .is_none()
    );

    world.cleanup().await.expect("cleanup");
}

#[tokio::test]
async fn should_reject_duplicate_combination_regardless_of_option_order() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let mut world = VariantWorld::new(pool);
    let (color, color_options) = world.create_select_attribute().await.expect("color");
    let (size, size_options) = world.create_select_attribute().await.expect("size");
    let product_type = world
        .create_product_type(&[color.id(), size.id()], &[], true)
        .await
        .expect("product type");
    let product = world
        .create_product(product_type.id(), None)
        .await
        .expect("product");

    let repository = world.variant_repository();

    let first = VariantWorld::variant(
        product.id(),
        vec![(color.id(), color_options[0]), (size.id(), size_options[0])],
        None,
        100,
        1,
    )
    .expect("first variant");

    repository
        .insert(first, Arc::clone(&world.type_catalog))
        .await
        .expect("insert first variant");

    // Same combination, options supplied in the opposite order.
    let shuffled = VariantWorld::variant(
        product.id(),
        vec![(size.id(), size_options[0]), (color.id(), color_options[0])],
        None,
        200,
        2,
    )
    .expect("shuffled variant");

    let result = repository
        .insert(shuffled, Arc::clone(&world.type_catalog))
        .await;

    assert!(
        matches!(
            result,
            Err(ProductVariantRepositoryError::DuplicateCombination)
        ),
        "expected DuplicateCombination, got {result:?}"
    );

    world.cleanup().await.expect("cleanup");
}

#[tokio::test]
async fn should_reject_case_insensitive_duplicate_sku_and_keep_winner_casing() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let mut world = VariantWorld::new(pool);
    let (color, options) = world.create_select_attribute().await.expect("attribute");
    let product_type = world
        .create_product_type(&[color.id()], &[], true)
        .await
        .expect("product type");
    let first_product = world
        .create_product(product_type.id(), None)
        .await
        .expect("first product");
    let second_product = world
        .create_product(product_type.id(), None)
        .await
        .expect("second product");

    let repository = world.variant_repository();

    let winner = VariantWorld::variant(
        first_product.id(),
        vec![(color.id(), options[0])],
        Some("AbC-42".to_owned()),
        100,
        1,
    )
    .expect("winner variant");

    repository
        .insert(winner.clone(), Arc::clone(&world.type_catalog))
        .await
        .expect("insert winner");

    let colliding = VariantWorld::variant(
        second_product.id(),
        vec![(color.id(), options[0])],
        Some("aBc-42".to_owned()),
        100,
        1,
    )
    .expect("colliding variant");

    let result = repository
        .insert(colliding, Arc::clone(&world.type_catalog))
        .await;

    assert!(
        matches!(result, Err(ProductVariantRepositoryError::DuplicateSku)),
        "expected DuplicateSku, got {result:?}"
    );

    let stored = repository
        .find_by_id(first_product.id(), winner.id())
        .await
        .expect("find winner")
        .expect("winner should exist");

    assert_eq!(stored.sku(), Some("AbC-42"), "winner casing is preserved");

    world.cleanup().await.expect("cleanup");
}

#[tokio::test]
async fn should_normalize_sku_trim_and_empty_to_none() {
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

    let padded = VariantWorld::variant(
        product.id(),
        vec![(color.id(), options[0])],
        Some("  PAD-1  ".to_owned()),
        100,
        1,
    )
    .expect("padded variant");

    repository
        .insert(padded.clone(), Arc::clone(&world.type_catalog))
        .await
        .expect("insert padded");

    let blank = VariantWorld::variant(
        product.id(),
        vec![(color.id(), options[1])],
        Some("   ".to_owned()),
        100,
        1,
    )
    .expect("blank variant");

    repository
        .insert(blank.clone(), Arc::clone(&world.type_catalog))
        .await
        .expect("insert blank");

    let stored_padded = repository
        .find_by_id(product.id(), padded.id())
        .await
        .expect("find padded")
        .expect("padded should exist");
    assert_eq!(stored_padded.sku(), Some("PAD-1"));

    let stored_blank = repository
        .find_by_id(product.id(), blank.id())
        .await
        .expect("find blank")
        .expect("blank should exist");
    assert_eq!(stored_blank.sku(), None);

    world.cleanup().await.expect("cleanup");
}

#[tokio::test]
async fn should_update_variant_with_optimistic_locking() {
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

    let variant = VariantWorld::variant(
        product.id(),
        vec![(color.id(), options[0])],
        Some("UPD-1".to_owned()),
        100,
        1,
    )
    .expect("variant");

    repository
        .insert(variant.clone(), Arc::clone(&world.type_catalog))
        .await
        .expect("insert variant");

    let mut updated = variant.clone();
    updated.change_price(250).expect("valid price");
    updated.change_stock_quantity(9).expect("valid stock");
    updated
        .change_sku(Some("UPD-2".to_owned()))
        .expect("valid sku");

    let saved = repository.update(updated).await.expect("update variant");

    assert_eq!(saved.price_minor(), 250);
    assert_eq!(saved.stock_quantity(), 9);
    assert_eq!(saved.sku(), Some("UPD-2"));
    assert!(saved.updated_at() > variant.updated_at());

    // The combination is immutable: the update path never writes it.
    assert_eq!(saved.combination(), variant.combination());

    // A stale copy (pre-update timestamps) now conflicts.
    let mut stale = variant.clone();
    stale.change_price(999).expect("valid price");

    let result = repository.update(stale).await;

    assert!(
        matches!(result, Err(ProductVariantRepositoryError::Conflict)),
        "expected Conflict, got {result:?}"
    );

    world.cleanup().await.expect("cleanup");
}

#[tokio::test]
async fn should_reject_sku_collision_on_update() {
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

    let first = VariantWorld::variant(
        product.id(),
        vec![(color.id(), options[0])],
        Some("ONE".to_owned()),
        100,
        1,
    )
    .expect("first variant");

    let second = VariantWorld::variant(
        product.id(),
        vec![(color.id(), options[1])],
        Some("TWO".to_owned()),
        100,
        1,
    )
    .expect("second variant");

    repository
        .insert(first, Arc::clone(&world.type_catalog))
        .await
        .expect("insert first");
    repository
        .insert(second.clone(), Arc::clone(&world.type_catalog))
        .await
        .expect("insert second");

    let mut colliding = second;
    colliding
        .change_sku(Some("one".to_owned()))
        .expect("valid sku");

    let result = repository.update(colliding).await;

    assert!(
        matches!(result, Err(ProductVariantRepositoryError::DuplicateSku)),
        "expected DuplicateSku, got {result:?}"
    );

    world.cleanup().await.expect("cleanup");
}

#[tokio::test]
async fn should_delete_variant_and_return_product_to_simple() {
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

    let variant = VariantWorld::variant(product.id(), vec![(color.id(), options[0])], None, 100, 0)
        .expect("variant");

    repository
        .insert(variant.clone(), Arc::clone(&world.type_catalog))
        .await
        .expect("insert variant");

    repository
        .delete(product.id(), variant.id())
        .await
        .expect("delete variant");

    assert!(
        repository
            .find_by_id(product.id(), variant.id())
            .await
            .expect("find after delete")
            .is_none()
    );
    assert!(
        !repository
            .has_variants(product.id())
            .await
            .expect("has variants after delete"),
        "deleting the last variant returns the product to Simple"
    );

    // And product-level price is writable again.
    let mut repriced = product.clone();
    repriced
        .change_price(555, product.currency().to_owned())
        .expect("valid price");

    world
        .product_repository
        .update(repriced, &[color.id()])
        .await
        .expect("product price update allowed again in Simple mode");

    // Deleting again reports NotFound.
    let result = repository.delete(product.id(), variant.id()).await;

    assert!(
        matches!(result, Err(ProductVariantRepositoryError::NotFound)),
        "expected NotFound, got {result:?}"
    );

    world.cleanup().await.expect("cleanup");
}

#[tokio::test]
async fn should_cascade_variants_on_product_delete() {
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
        .insert(variant.clone(), Arc::clone(&world.type_catalog))
        .await
        .expect("insert variant");

    // Zero the variant stock first: product deletion is guarded
    // against positive stock, and the cascade below is what this
    // test exercises.
    let mut zeroed = variant.clone();
    zeroed.change_stock_quantity(0).expect("valid stock");

    repository.update(zeroed).await.expect("zero variant stock");

    world
        .product_repository
        .delete(product.id())
        .await
        .expect("delete product");

    assert!(
        repository
            .find_by_id(product.id(), variant.id())
            .await
            .expect("find after product delete")
            .is_none(),
        "variants cascade with their product"
    );

    world.cleanup().await.expect("cleanup");
}

#[tokio::test]
async fn should_reject_delete_when_variant_has_positive_stock() {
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

    let variant = VariantWorld::variant(product.id(), vec![(color.id(), options[0])], None, 100, 3)
        .expect("variant");

    repository
        .insert(variant.clone(), Arc::clone(&world.type_catalog))
        .await
        .expect("insert variant");

    let result = repository.delete(product.id(), variant.id()).await;

    assert!(
        matches!(result, Err(ProductVariantRepositoryError::VariantHasStock)),
        "expected VariantHasStock, got {result:?}"
    );

    // The variant is untouched by the rejected deletion.
    let stored = repository
        .find_by_id(product.id(), variant.id())
        .await
        .expect("find variant")
        .expect("variant should still exist");

    assert_eq!(stored.stock_quantity(), 3);

    world.cleanup().await.expect("cleanup");
}

#[tokio::test]
async fn should_allow_delete_after_stock_is_zeroed() {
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

    let variant = VariantWorld::variant(product.id(), vec![(color.id(), options[0])], None, 100, 3)
        .expect("variant");

    repository
        .insert(variant.clone(), Arc::clone(&world.type_catalog))
        .await
        .expect("insert variant");

    // Zero the stock through the normal update path, then delete.
    let mut zeroed = variant.clone();
    zeroed.change_stock_quantity(0).expect("valid stock");

    repository.update(zeroed).await.expect("zero the stock");

    repository
        .delete(product.id(), variant.id())
        .await
        .expect("delete with zero stock");

    assert!(
        repository
            .find_by_id(product.id(), variant.id())
            .await
            .expect("find after delete")
            .is_none()
    );
    assert!(
        !repository
            .has_variants(product.id())
            .await
            .expect("has variants after delete"),
        "deleting the last (zero-stock) variant returns the product to Simple"
    );

    world.cleanup().await.expect("cleanup");
}

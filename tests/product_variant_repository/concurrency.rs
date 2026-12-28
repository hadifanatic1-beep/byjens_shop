use std::sync::Arc;

use chrono::Utc;

use byjens_shop::features::{
    product::{
        application::ports::{
            ProductRepository, ProductRepositoryError, ProductVariantRepository,
            ProductVariantRepositoryError,
        },
        domain::ProductAttributeValue,
    },
    product_type::application::ports::{ProductTypeRepository, ProductTypeRepositoryError},
};

use crate::{common::database, product_variant_repository::world::VariantWorld};

/// Two first-variant creates with different combinations both
/// succeed; the product becomes Variable with both variants.
#[tokio::test]
async fn concurrent_first_creates_both_succeed() {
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

    let first_repo = world.variant_repository();
    let second_repo = world.variant_repository();
    let catalog = Arc::clone(&world.type_catalog);

    let first = VariantWorld::variant(product.id(), vec![(color.id(), options[0])], None, 100, 1)
        .expect("first variant");
    let second = VariantWorld::variant(product.id(), vec![(color.id(), options[1])], None, 200, 2)
        .expect("second variant");

    let (first_result, second_result) = tokio::join!(
        first_repo.insert(first, Arc::clone(&catalog)),
        second_repo.insert(second, Arc::clone(&catalog)),
    );

    first_result.expect("first concurrent create should succeed");
    second_result.expect("second concurrent create should succeed");

    let listed = first_repo
        .list_by_product(product.id())
        .await
        .expect("list variants");
    assert_eq!(listed.len(), 2);

    world.cleanup().await.expect("cleanup");
}

/// Two concurrent creates of the same combination: exactly one
/// wins; the loser gets DuplicateCombination.
#[tokio::test]
async fn concurrent_same_combination_exactly_one_wins() {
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

    let first_repo = world.variant_repository();
    let second_repo = world.variant_repository();
    let catalog = Arc::clone(&world.type_catalog);

    let first = VariantWorld::variant(product.id(), vec![(color.id(), options[0])], None, 100, 1)
        .expect("first variant");
    let second = VariantWorld::variant(product.id(), vec![(color.id(), options[0])], None, 200, 2)
        .expect("second variant");

    let (first_result, second_result) = tokio::join!(
        first_repo.insert(first, Arc::clone(&catalog)),
        second_repo.insert(second, Arc::clone(&catalog)),
    );

    let successes = [first_result.is_ok(), second_result.is_ok()]
        .iter()
        .filter(|ok| **ok)
        .count();
    assert_eq!(successes, 1, "exactly one create should win");

    let loser = if first_result.is_err() {
        first_result
    } else {
        second_result
    };

    assert!(
        matches!(
            loser,
            Err(ProductVariantRepositoryError::DuplicateCombination)
        ),
        "loser should get DuplicateCombination, got {loser:?}"
    );

    let listed = first_repo
        .list_by_product(product.id())
        .await
        .expect("list variants");
    assert_eq!(listed.len(), 1);

    world.cleanup().await.expect("cleanup");
}

/// Variant create racing product-type archive: exactly one legal
/// serialization — create-then-archive (variant exists) or
/// archive-then-create-rejected (ProductTypeNotActive).
#[tokio::test]
async fn concurrent_create_vs_archive() {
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

    let variant_repo = world.variant_repository();
    let type_repo = world.product_type_repository.clone();
    let catalog = Arc::clone(&world.type_catalog);
    let type_id = product_type.id();

    let variant = VariantWorld::variant(product.id(), vec![(color.id(), options[0])], None, 100, 1)
        .expect("variant");
    let variant_id = variant.id();

    let (create_result, archive_result) =
        tokio::join!(variant_repo.insert(variant, catalog), async move {
            let mut loaded = type_repo
                .find_by_id(type_id)
                .await
                .expect("load type for archive");
            let loaded = loaded.as_mut().expect("type should exist");
            let expected = loaded.updated_at();
            loaded.archive(Utc::now()).expect("archive");
            type_repo.update(loaded.clone(), expected).await
        },);

    archive_result.expect("archive should succeed in either serialization");

    match create_result {
        Ok(()) => {
            assert!(
                variant_repo
                    .find_by_id(product.id(), variant_id)
                    .await
                    .expect("find variant")
                    .is_some(),
                "create-then-archive: variant must exist"
            );
        }
        Err(error) => {
            assert!(
                matches!(error, ProductVariantRepositoryError::ProductTypeNotActive),
                "archive-then-create must fail ProductTypeNotActive, got {error:?}"
            );
            assert!(
                variant_repo
                    .find_by_id(product.id(), variant_id)
                    .await
                    .expect("find variant")
                    .is_none(),
                "archive-then-create: no variant may exist"
            );
        }
    }

    world.cleanup().await.expect("cleanup");
}

/// Variant create racing detach of one of its axes: exactly one
/// succeeds; the loser fails with the protocol error.
#[tokio::test]
async fn concurrent_create_vs_axis_detach() {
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

    let variant_repo = world.variant_repository();
    let type_repo = world.product_type_repository.clone();
    let catalog = Arc::clone(&world.type_catalog);
    let guard = Arc::clone(&world.variant_guard);
    let type_id = product_type.id();
    let size_id = size.id();

    let variant = VariantWorld::variant(
        product.id(),
        vec![(color.id(), color_options[0]), (size.id(), size_options[0])],
        None,
        100,
        1,
    )
    .expect("variant");
    let variant_id = variant.id();

    let (create_result, detach_result) = tokio::join!(
        variant_repo.insert(variant, catalog),
        type_repo.detach_attribute(type_id, size_id, guard),
    );

    let successes = [create_result.is_ok(), detach_result.is_ok()]
        .iter()
        .filter(|ok| **ok)
        .count();
    assert_eq!(successes, 1, "exactly one of create/detach should win");

    if create_result.is_ok() {
        assert!(
            matches!(
                detach_result,
                Err(ProductTypeRepositoryError::ProductTypeHasVariants)
            ),
            "detach after create must fail ProductTypeHasVariants, got {detach_result:?}"
        );
        assert!(
            variant_repo
                .find_by_id(product.id(), variant_id)
                .await
                .expect("find variant")
                .is_some()
        );
    } else {
        assert!(
            matches!(
                create_result,
                Err(ProductVariantRepositoryError::VariantAxesChanged)
            ),
            "create after detach must fail VariantAxesChanged, got {create_result:?}"
        );
        assert!(
            variant_repo
                .list_by_product(product.id())
                .await
                .expect("list variants")
                .is_empty()
        );
    }

    world.cleanup().await.expect("cleanup");
}

/// Last-variant delete racing a product price update: the update
/// either loses (ProductIsVariable) or runs after the product is
/// Simple again. Never both-successful with the variant remaining.
#[tokio::test]
async fn concurrent_last_delete_vs_price_update() {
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
    let original_price = product.price_minor();

    let variant_repo = world.variant_repository();
    // Zero stock: deletion is allowed under the stock policy, so
    // this race is purely delete-vs-price-update serialization.
    let variant = VariantWorld::variant(product.id(), vec![(color.id(), options[0])], None, 100, 0)
        .expect("variant");
    let variant_id = variant.id();

    variant_repo
        .insert(variant, Arc::clone(&world.type_catalog))
        .await
        .expect("insert variant");

    let delete_repo = world.variant_repository();
    let product_repo = world.product_repository.clone();
    let product_id = product.id();
    let currency = product.currency().to_owned();
    let axis_id = color.id();

    let (delete_result, update_result) =
        tokio::join!(delete_repo.delete(product_id, variant_id), async move {
            let mut loaded = product_repo
                .find_by_id(product_id)
                .await
                .expect("load product")
                .expect("product should exist");
            loaded.change_price(4242, currency).expect("valid price");
            product_repo.update(loaded, &[axis_id]).await
        },);

    delete_result.expect("delete should succeed in either serialization");

    let stored = world
        .product_repository
        .find_by_id(product_id)
        .await
        .expect("reload product")
        .expect("product should exist");

    match update_result {
        Ok(_) => {
            assert_eq!(
                stored.price_minor(),
                4242,
                "update-then-delete serialization: new price must be stored"
            );
        }
        Err(error) => {
            assert!(
                matches!(error, ProductRepositoryError::ProductIsVariable),
                "delete-serialized update must fail ProductIsVariable, got {error:?}"
            );
            assert_eq!(
                stored.price_minor(),
                original_price,
                "rejected update must not change the price"
            );
        }
    }

    assert!(
        !world
            .variant_repository()
            .has_variants(product_id)
            .await
            .expect("has variants"),
        "variant is gone in both serializations"
    );

    world.cleanup().await.expect("cleanup");
}

/// Two concurrent updates of the same variant from the same loaded
/// version: exactly one wins; the loser conflicts.
#[tokio::test]
async fn concurrent_variant_updates_one_conflicts() {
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

    let first_repo = world.variant_repository();
    let second_repo = world.variant_repository();

    let mut first = variant.clone();
    first.change_price(111).expect("valid price");
    let mut second = variant.clone();
    second.change_price(222).expect("valid price");

    let (first_result, second_result) =
        tokio::join!(first_repo.update(first), second_repo.update(second));

    let successes = [first_result.is_ok(), second_result.is_ok()]
        .iter()
        .filter(|ok| **ok)
        .count();
    assert_eq!(successes, 1, "exactly one update should win");

    let loser = if first_result.is_err() {
        first_result
    } else {
        second_result
    };

    assert!(
        matches!(loser, Err(ProductVariantRepositoryError::Conflict)),
        "loser should get Conflict, got {loser:?}"
    );

    let stored = repository
        .find_by_id(product.id(), variant.id())
        .await
        .expect("find variant")
        .expect("variant should exist");

    assert!(
        [111, 222].contains(&stored.price_minor()),
        "stored price must be one of the two updates, got {}",
        stored.price_minor()
    );

    world.cleanup().await.expect("cleanup");
}

/// The same SKU (differing only in casing) on two different
/// products concurrently: exactly one insert wins.
#[tokio::test]
async fn concurrent_sku_collision_across_products() {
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

    let first_repo = world.variant_repository();
    let second_repo = world.variant_repository();
    let catalog = Arc::clone(&world.type_catalog);

    let first = VariantWorld::variant(
        first_product.id(),
        vec![(color.id(), options[0])],
        Some("Race-SKU".to_owned()),
        100,
        1,
    )
    .expect("first variant");
    let second = VariantWorld::variant(
        second_product.id(),
        vec![(color.id(), options[0])],
        Some("race-sku".to_owned()),
        100,
        1,
    )
    .expect("second variant");

    let (first_result, second_result) = tokio::join!(
        first_repo.insert(first, Arc::clone(&catalog)),
        second_repo.insert(second, Arc::clone(&catalog)),
    );

    let successes = [first_result.is_ok(), second_result.is_ok()]
        .iter()
        .filter(|ok| **ok)
        .count();
    assert_eq!(successes, 1, "exactly one SKU should win");

    let loser = if first_result.is_err() {
        first_result
    } else {
        second_result
    };

    assert!(
        matches!(loser, Err(ProductVariantRepositoryError::DuplicateSku)),
        "loser should get DuplicateSku, got {loser:?}"
    );

    world.cleanup().await.expect("cleanup");
}

/// Setting a product-level axis value racing the first variant
/// create: exactly one wins; the loser fails with the protocol
/// error (ProductHasAxisValues / ProductIsVariable).
#[tokio::test]
async fn concurrent_axis_value_set_vs_first_create() {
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

    let variant_repo = world.variant_repository();
    let product_repo = world.product_repository.clone();
    let catalog = Arc::clone(&world.type_catalog);
    let product_id = product.id();
    let axis_id = color.id();
    let axis_option = options[1];

    let variant = VariantWorld::variant(product.id(), vec![(color.id(), options[0])], None, 100, 1)
        .expect("variant");

    let (create_result, set_result) =
        tokio::join!(variant_repo.insert(variant, catalog), async move {
            let mut loaded = product_repo
                .find_by_id(product_id)
                .await
                .expect("load product")
                .expect("product should exist");
            loaded.set_attribute_value(ProductAttributeValue::with_option(axis_id, axis_option));
            product_repo.update(loaded, &[axis_id]).await
        },);

    let successes = [create_result.is_ok(), set_result.is_ok()]
        .iter()
        .filter(|ok| **ok)
        .count();
    assert_eq!(successes, 1, "exactly one of create/set should win");

    if create_result.is_ok() {
        assert!(
            matches!(set_result, Err(ProductRepositoryError::ProductIsVariable)),
            "set after create must fail ProductIsVariable, got {set_result:?}"
        );
    } else {
        assert!(
            matches!(
                create_result,
                Err(ProductVariantRepositoryError::ProductHasAxisValues)
            ),
            "create after set must fail ProductHasAxisValues, got {create_result:?}"
        );
    }

    world.cleanup().await.expect("cleanup");
}

/// Deleting the only variant while creating another: both succeed
/// (serialized by the product lock in either order) and the new
/// variant remains.
#[tokio::test]
async fn concurrent_delete_and_create_another_variant() {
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
    let existing =
        VariantWorld::variant(product.id(), vec![(color.id(), options[0])], None, 100, 0)
            .expect("existing variant");

    repository
        .insert(existing.clone(), Arc::clone(&world.type_catalog))
        .await
        .expect("insert existing variant");

    let delete_repo = world.variant_repository();
    let create_repo = world.variant_repository();
    let catalog = Arc::clone(&world.type_catalog);

    let replacement =
        VariantWorld::variant(product.id(), vec![(color.id(), options[1])], None, 200, 2)
            .expect("replacement variant");
    let replacement_id = replacement.id();

    let (delete_result, create_result) = tokio::join!(
        delete_repo.delete(product.id(), existing.id()),
        create_repo.insert(replacement, catalog),
    );

    delete_result.expect("delete should succeed");
    create_result.expect("create should succeed");

    let listed = repository
        .list_by_product(product.id())
        .await
        .expect("list variants");

    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].id(), replacement_id);

    world.cleanup().await.expect("cleanup");
}

/// Attaching a second axis racing a first variant create for the
/// single-axis combination: exactly one wins.
#[tokio::test]
async fn concurrent_attach_axis_vs_first_create() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let mut world = VariantWorld::new(pool);
    let (color, options) = world.create_select_attribute().await.expect("color");
    let (size, _size_options) = world.create_select_attribute().await.expect("size");
    let product_type = world
        .create_product_type(&[color.id()], &[], true)
        .await
        .expect("product type");
    let product = world
        .create_product(product_type.id(), None)
        .await
        .expect("product");

    let variant_repo = world.variant_repository();
    let type_repo = world.product_type_repository.clone();
    let catalog = Arc::clone(&world.type_catalog);
    let guard = Arc::clone(&world.variant_guard);
    let type_id = product_type.id();
    let size_id = size.id();

    let variant = VariantWorld::variant(product.id(), vec![(color.id(), options[0])], None, 100, 1)
        .expect("variant");

    let (create_result, attach_result) = tokio::join!(
        variant_repo.insert(variant, catalog),
        type_repo.attach_attribute(type_id, size_id, false, true, guard),
    );

    let successes = [create_result.is_ok(), attach_result.is_ok()]
        .iter()
        .filter(|ok| **ok)
        .count();
    assert_eq!(successes, 1, "exactly one of create/attach should win");

    if create_result.is_ok() {
        assert!(
            matches!(
                attach_result,
                Err(ProductTypeRepositoryError::ProductTypeHasVariants)
            ),
            "attach after create must fail ProductTypeHasVariants, got {attach_result:?}"
        );
    } else {
        assert!(
            matches!(
                create_result,
                Err(ProductVariantRepositoryError::VariantAxesChanged)
            ),
            "create after attach must fail VariantAxesChanged, got {create_result:?}"
        );
    }

    world.cleanup().await.expect("cleanup");
}

/// Stock increase (0 -> 5) racing deletion: exactly one legal
/// serialization. Update-first means deletion sees stock 5 under
/// the locks and is rejected; delete-first means the update then
/// finds the variant gone. The stock invariant is never bypassed.
#[tokio::test]
async fn concurrent_stock_increase_vs_delete() {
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

    let mut increased = variant.clone();
    increased.change_stock_quantity(5).expect("valid stock");

    let update_repo = world.variant_repository();
    let delete_repo = world.variant_repository();

    let (update_result, delete_result) = tokio::join!(
        update_repo.update(increased),
        delete_repo.delete(product.id(), variant.id()),
    );

    let stored = repository
        .find_by_id(product.id(), variant.id())
        .await
        .expect("find variant after race");

    match (update_result, delete_result) {
        (Ok(_), Err(ProductVariantRepositoryError::VariantHasStock)) => {
            let stored = stored.expect("update-first: variant must exist");
            assert_eq!(stored.stock_quantity(), 5);
        }
        (Err(ProductVariantRepositoryError::NotFound), Ok(())) => {
            assert!(stored.is_none(), "delete-first: variant must be gone");
        }
        (update, delete) => {
            panic!("illegal serialization: update={update:?} delete={delete:?} stored={stored:?}")
        }
    }

    world.cleanup().await.expect("cleanup");
}

/// Stock decrease to zero (5 -> 0) racing deletion: the update
/// always lands (deletion can only reject, never commit first
/// while stock is positive); deletion succeeds only if it locks
/// after the zeroing update committed.
#[tokio::test]
async fn concurrent_stock_decrease_to_zero_vs_delete() {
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

    let variant = VariantWorld::variant(product.id(), vec![(color.id(), options[0])], None, 100, 5)
        .expect("variant");

    repository
        .insert(variant.clone(), Arc::clone(&world.type_catalog))
        .await
        .expect("insert variant");

    let mut zeroed = variant.clone();
    zeroed.change_stock_quantity(0).expect("valid stock");

    let update_repo = world.variant_repository();
    let delete_repo = world.variant_repository();

    let (update_result, delete_result) = tokio::join!(
        update_repo.update(zeroed),
        delete_repo.delete(product.id(), variant.id()),
    );

    update_result.expect("zeroing update must succeed in either serialization");

    let stored = repository
        .find_by_id(product.id(), variant.id())
        .await
        .expect("find variant after race");

    match delete_result {
        Ok(()) => {
            assert!(
                stored.is_none(),
                "delete after zeroing: variant must be gone"
            );
        }
        Err(ProductVariantRepositoryError::VariantHasStock) => {
            let stored = stored.expect("delete rejected: variant must exist");
            assert_eq!(stored.stock_quantity(), 0, "zeroing update must be visible");
        }
        Err(error) => panic!("unexpected delete error: {error:?}"),
    }

    world.cleanup().await.expect("cleanup");
}

/// Two stock updates (to 0 and to 9) racing each other and a
/// deletion, all from the same loaded version: exactly one update
/// wins (the loser conflicts or finds the variant deleted), and
/// deletion succeeds only when the zeroing update won and
/// committed first. No update is lost silently and the stock
/// invariant holds in every serialization.
#[tokio::test]
async fn concurrent_stock_updates_and_delete_preserve_invariant() {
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

    let variant = VariantWorld::variant(product.id(), vec![(color.id(), options[0])], None, 100, 5)
        .expect("variant");

    repository
        .insert(variant.clone(), Arc::clone(&world.type_catalog))
        .await
        .expect("insert variant");

    let mut zeroed = variant.clone();
    zeroed.change_stock_quantity(0).expect("valid stock");

    let mut increased = variant.clone();
    increased.change_stock_quantity(9).expect("valid stock");

    let zero_repo = world.variant_repository();
    let increase_repo = world.variant_repository();
    let delete_repo = world.variant_repository();

    let (zero_result, increase_result, delete_result) = tokio::join!(
        zero_repo.update(zeroed),
        increase_repo.update(increased),
        delete_repo.delete(product.id(), variant.id()),
    );

    // Exactly one of the two stock updates wins.
    let zero_won = zero_result.is_ok();
    let increase_won = increase_result.is_ok();
    assert!(
        zero_won ^ increase_won,
        "exactly one stock update must win (zero={zero_result:?} increase={increase_result:?})"
    );

    // The loser either conflicts (variant still there, version moved)
    // or finds it deleted (only possible when the zeroing update won
    // and deletion committed before the loser locked).
    let loser = if zero_won {
        &increase_result
    } else {
        &zero_result
    };
    assert!(
        matches!(
            loser,
            Err(ProductVariantRepositoryError::Conflict)
                | Err(ProductVariantRepositoryError::NotFound)
        ),
        "losing update must conflict or find the variant deleted, got {loser:?}"
    );

    let winner_stock = if zero_won { 0 } else { 9 };

    let stored = repository
        .find_by_id(product.id(), variant.id())
        .await
        .expect("find variant after race");

    match delete_result {
        Ok(()) => {
            assert!(stored.is_none(), "successful delete: variant must be gone");
            assert!(
                zero_won,
                "delete may only succeed after the zeroing update won"
            );
        }
        Err(ProductVariantRepositoryError::VariantHasStock) => {
            let stored = stored.expect("rejected delete: variant must exist");
            assert_eq!(
                stored.stock_quantity(),
                winner_stock,
                "stored stock must equal the winning update"
            );
        }
        Err(error) => panic!("unexpected delete error: {error:?}"),
    }

    world.cleanup().await.expect("cleanup");
}

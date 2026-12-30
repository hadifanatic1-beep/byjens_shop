use chrono::{TimeZone, Utc};

use crate::features::product::domain::{
    ProductId, ProductVariantId, SellableItem, SellableItemId, SellableItemOwner,
};

fn now() -> chrono::DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0).unwrap()
}

#[test]
fn should_create_product_level_item_with_stable_identity() {
    let product_id = ProductId::new();
    let item_id = SellableItemId::new();

    let created = SellableItem::create(
        item_id,
        SellableItemOwner::Product(product_id),
        now(),
    );

    assert_eq!(created.id(), item_id);
    assert_eq!(created.owner(), SellableItemOwner::Product(product_id));
    assert_eq!(created.product_id(), Some(product_id));
    assert_eq!(created.product_variant_id(), None);
    assert_eq!(created.created_at(), now());
}

#[test]
fn should_create_variant_level_item_with_stable_identity() {
    let variant_id = ProductVariantId::new();
    let item_id = SellableItemId::new();

    let created = SellableItem::create(
        item_id,
        SellableItemOwner::ProductVariant(variant_id),
        now(),
    );

    assert_eq!(created.id(), item_id);
    assert_eq!(
        created.owner(),
        SellableItemOwner::ProductVariant(variant_id)
    );
    assert_eq!(created.product_id(), None);
    assert_eq!(created.product_variant_id(), Some(variant_id));
    assert_eq!(created.created_at(), now());
}

#[test]
fn owner_accessors_report_exactly_one_side() {
    let product_owner = SellableItemOwner::Product(ProductId::new());
    assert!(product_owner.product_id().is_some());
    assert_eq!(product_owner.product_variant_id(), None);

    let variant_owner = SellableItemOwner::ProductVariant(ProductVariantId::new());
    assert_eq!(variant_owner.product_id(), None);
    assert!(variant_owner.product_variant_id().is_some());
}

#[test]
fn should_reconstitute_an_equal_item() {
    let item_id = SellableItemId::new();
    let owner = SellableItemOwner::ProductVariant(ProductVariantId::new());

    let created = SellableItem::create(item_id, owner, now());
    let reconstituted = SellableItem::reconstitute(item_id, owner, now());

    assert_eq!(created, reconstituted);
}

#[test]
fn items_differ_by_identity_or_owner() {
    let owner = SellableItemOwner::Product(ProductId::new());
    let item = SellableItem::create(SellableItemId::new(), owner, now());

    let other_id = SellableItem::create(SellableItemId::new(), owner, now());
    assert_ne!(item, other_id, "identity is part of equality");

    let other_owner_item = SellableItem::create(
        item.id(),
        SellableItemOwner::ProductVariant(ProductVariantId::new()),
        now(),
    );
    assert_ne!(item, other_owner_item, "owner is part of equality");
}

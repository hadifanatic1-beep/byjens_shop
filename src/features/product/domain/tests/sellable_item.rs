use chrono::{TimeZone, Utc};

use crate::{
    features::product::domain::{
        Currency, InventoryPolicy, Money, MoneyError, ProductId, SellableItem, SellableItemError,
        SellableItemId, SellableItemOption, SellableItemStatus, Sku,
    },
    shared::kernel::{AttributeId, AttributeOptionId},
};

fn now() -> chrono::DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0).unwrap()
}

fn later() -> chrono::DateTime<Utc> {
    now() + chrono::Duration::seconds(60)
}

fn option(attribute_id: AttributeId, option_id: AttributeOptionId) -> SellableItemOption {
    SellableItemOption {
        attribute_id,
        option_id,
    }
}

fn money() -> Money {
    Money::new(12_990_000, "IRR").unwrap()
}

fn item(
    sku: Option<String>,
    combination: Vec<SellableItemOption>,
) -> Result<SellableItem, SellableItemError> {
    SellableItem::create(
        SellableItemId::new(),
        ProductId::new(),
        sku,
        money(),
        combination,
        InventoryPolicy::StockManaged,
        now(),
    )
}

#[test]
fn should_create_draft_item_with_explicit_fields() {
    let product_id = ProductId::new();
    let item_id = SellableItemId::new();
    let created = SellableItem::create(
        item_id,
        product_id,
        Some("BOOK-001".to_owned()),
        money(),
        Vec::new(),
        InventoryPolicy::NonStockManaged,
        now(),
    )
    .unwrap();

    assert_eq!(created.id(), item_id);
    assert_eq!(created.product_id(), product_id);
    assert_eq!(created.sku().map(Sku::as_str), Some("BOOK-001"));
    assert_eq!(created.price().amount_minor(), 12_990_000);
    assert_eq!(created.price().currency().as_str(), "IRR");
    assert!(created.combination().is_empty());
    assert_eq!(created.status(), SellableItemStatus::Draft);
    assert_eq!(
        created.desired_inventory_policy(),
        InventoryPolicy::NonStockManaged
    );
    assert_eq!(created.sync_seq(), 0);
    assert_eq!(created.created_at(), now());
    assert_eq!(created.updated_at(), now());
}

#[test]
fn should_reject_negative_price_and_invalid_currency() {
    assert_eq!(
        Money::new(-1, "IRR"),
        Err(MoneyError::InvalidPrice),
        "negative amounts are rejected"
    );
    assert_eq!(
        Money::new(0, "IR"),
        Err(MoneyError::Currency(
            crate::features::product::domain::CurrencyError::InvalidCurrency
        )),
        "there is no default currency"
    );
    assert!(Money::new(0, "IRR1").is_err());
    assert!(Money::new(0, "I1R").is_err());
    assert_eq!(Money::new(0, " irr ").unwrap().currency().as_str(), "IRR");
    assert_eq!(Currency::new("usd").unwrap().as_str(), "USD");
}

#[test]
fn should_reject_non_ascii_and_malformed_currency_codes() {
    use crate::features::product::domain::CurrencyError;

    for invalid in [
        "ÉUR",  // non-ASCII letter (2 bytes, still rejected)
        "ÄBC",  // non-ASCII letter
        "EUß",  // non-ASCII letter
        "ÉU",   // 3 bytes but not ASCII alphabetic
        "E1R",  // digit
        "EU!",  // punctuation
        "EU R", // interior whitespace
        "EU",   // too short
        "EURO", // too long
        "",     // empty — never a silent default
        "   ",  // blank after trimming
    ] {
        assert_eq!(
            Currency::new(invalid),
            Err(CurrencyError::InvalidCurrency),
            "{invalid:?} must be rejected"
        );
    }

    assert_eq!(Currency::new("\teUr\n").unwrap().as_str(), "EUR");
}

#[test]
fn should_normalize_sku_by_trimming_and_mapping_empty_to_none() {
    let mut created = item(Some("  AbC-1  ".to_owned()), Vec::new()).unwrap();
    assert_eq!(
        created.sku().map(Sku::as_str),
        Some("AbC-1"),
        "original casing is preserved after trimming"
    );

    created.change_sku(Some("   ".to_owned()), later()).unwrap();
    assert_eq!(created.sku(), None);

    created.change_sku(None, later()).unwrap();
    assert_eq!(created.sku(), None);

    let exactly_max = "a".repeat(64);
    created
        .change_sku(Some(exactly_max.clone()), later())
        .unwrap();
    assert_eq!(created.sku().map(Sku::as_str), Some(exactly_max.as_str()));

    assert!(matches!(
        created.change_sku(Some("a".repeat(65)), later()),
        Err(SellableItemError::Sku(
            crate::features::product::domain::SkuError::TooLong { max: 64 }
        ))
    ));
    assert_eq!(
        created.sku().map(Sku::as_str),
        Some("a".repeat(64).as_str()),
        "a rejected change leaves the previous SKU intact"
    );
}

#[test]
fn should_reject_duplicate_attribute_in_combination() {
    let attribute_id = AttributeId::new();
    let combination = vec![
        option(attribute_id, AttributeOptionId::new()),
        option(attribute_id, AttributeOptionId::new()),
    ];

    assert_eq!(
        item(None, combination),
        Err(SellableItemError::DuplicateAttributeInCombination)
    );
}

#[test]
fn should_sort_combination_canonically_and_derive_key() {
    let first_attribute = AttributeId::from_uuid(
        uuid::Uuid::parse_str("00000000-0000-0000-0000-000000000001").unwrap(),
    );
    let second_attribute = AttributeId::from_uuid(
        uuid::Uuid::parse_str("00000000-0000-0000-0000-000000000002").unwrap(),
    );
    let first_option = AttributeOptionId::new();
    let second_option = AttributeOptionId::new();

    // Input in reverse canonical order.
    let created = item(
        None,
        vec![
            option(second_attribute, second_option),
            option(first_attribute, first_option),
        ],
    )
    .unwrap();

    assert_eq!(created.combination()[0].attribute_id, first_attribute);
    assert_eq!(created.combination()[1].attribute_id, second_attribute);
    assert_eq!(
        created.combination_key(),
        format!(
            "{}:{};{}:{}",
            first_attribute.value(),
            first_option.value(),
            second_attribute.value(),
            second_option.value()
        )
    );
}

#[test]
fn empty_combination_produces_empty_key() {
    let created = item(None, Vec::new()).unwrap();
    assert_eq!(created.combination_key(), "");
}

#[test]
fn should_allow_draft_combination_editing_including_partial_and_empty() {
    let attribute_id = AttributeId::new();
    let mut created = item(None, Vec::new()).unwrap();

    created
        .set_combination(
            vec![option(attribute_id, AttributeOptionId::new())],
            later(),
        )
        .unwrap();
    assert_eq!(created.combination().len(), 1);
    assert_eq!(created.updated_at(), later());

    created.set_combination(Vec::new(), later()).unwrap();
    assert!(created.combination().is_empty());
    assert_eq!(created.combination_key(), "");
}

#[test]
fn should_reject_combination_editing_when_active_or_archived() {
    let attribute_id = AttributeId::new();
    let mut created = item(None, vec![option(attribute_id, AttributeOptionId::new())]).unwrap();
    let original_key = created.combination_key();

    created.activate(later()).unwrap();
    assert_eq!(
        created.set_combination(Vec::new(), later()),
        Err(SellableItemError::CombinationImmutable)
    );

    created.archive(later()).unwrap();
    assert_eq!(
        created.set_combination(Vec::new(), later()),
        Err(SellableItemError::CombinationImmutable)
    );
    assert_eq!(
        created.combination_key(),
        original_key,
        "rejected edits never mutate the combination"
    );
}

#[test]
fn should_follow_valid_lifecycle_transitions() {
    let mut created = item(None, Vec::new()).unwrap();
    assert_eq!(created.status(), SellableItemStatus::Draft);

    created.activate(later()).unwrap();
    assert_eq!(created.status(), SellableItemStatus::Active);
    assert_eq!(created.sync_seq(), 1, "first activation assigns sequence 1");

    created.archive(later()).unwrap();
    assert_eq!(created.status(), SellableItemStatus::Archived);
    assert_eq!(created.sync_seq(), 2, "archiving an active item advances");

    created.restore(later()).unwrap();
    assert_eq!(created.status(), SellableItemStatus::Active);
    assert_eq!(created.sync_seq(), 3, "restoration advances again");

    let mut draft = item(None, Vec::new()).unwrap();
    draft.archive(later()).unwrap();
    assert_eq!(draft.status(), SellableItemStatus::Archived);
    assert_eq!(
        draft.sync_seq(),
        0,
        "archiving a never-activated draft assigns no sequence"
    );
}

#[test]
fn should_reject_invalid_and_same_state_lifecycle_transitions() {
    let mut created = item(None, Vec::new()).unwrap();

    assert_eq!(
        created.restore(later()),
        Err(SellableItemError::InvalidStatusTransition {
            from: SellableItemStatus::Draft,
            to: SellableItemStatus::Active,
        }),
        "restore requires an archived item"
    );

    created.activate(later()).unwrap();
    assert_eq!(
        created.activate(later()),
        Err(SellableItemError::InvalidStatusTransition {
            from: SellableItemStatus::Active,
            to: SellableItemStatus::Active,
        }),
        "activating an active item is not a no-op"
    );

    created.archive(later()).unwrap();
    assert_eq!(
        created.archive(later()),
        Err(SellableItemError::InvalidStatusTransition {
            from: SellableItemStatus::Archived,
            to: SellableItemStatus::Archived,
        })
    );
    assert_eq!(
        created.activate(later()),
        Err(SellableItemError::InvalidStatusTransition {
            from: SellableItemStatus::Archived,
            to: SellableItemStatus::Active,
        }),
        "archived items return via restore, preserving the combination"
    );
}

#[test]
fn archive_and_restore_preserve_the_original_combination() {
    let attribute_id = AttributeId::new();
    let option_id = AttributeOptionId::new();
    let mut created = item(None, vec![option(attribute_id, option_id)]).unwrap();
    let original = created.combination().to_vec();
    let original_key = created.combination_key();

    created.activate(later()).unwrap();
    created.archive(later()).unwrap();
    created.restore(later()).unwrap();

    assert_eq!(created.combination(), original.as_slice());
    assert_eq!(created.combination_key(), original_key);
}

#[test]
fn sync_seq_changes_only_through_lifecycle_transitions() {
    // Sequence assignment is encapsulated in lifecycle operations:
    // there is no generic advance/setter to call here.
    let mut created = item(None, Vec::new()).unwrap();
    assert_eq!(created.sync_seq(), 0);

    created.activate(later()).unwrap();
    assert_eq!(created.sync_seq(), 1);

    created.archive(later()).unwrap();
    assert_eq!(created.sync_seq(), 2, "archived retains its sequence");

    created.restore(later()).unwrap();
    assert_eq!(created.sync_seq(), 3);

    // Overflow during a lifecycle transition is rejected instead
    // of wrapping, and the failed transition changes nothing.
    let mut maxed = SellableItem::reconstitute(
        SellableItemId::new(),
        ProductId::new(),
        None,
        money(),
        Vec::new(),
        SellableItemStatus::Active,
        InventoryPolicy::StockManaged,
        u64::MAX,
        now(),
        now(),
    )
    .unwrap();
    let snapshot = maxed.clone();
    assert_eq!(
        maxed.archive(later()),
        Err(SellableItemError::InvalidSyncSequence)
    );
    assert_eq!(maxed, snapshot);
}

#[test]
fn should_reconstitute_and_support_both_inventory_policies() {
    assert_eq!(
        InventoryPolicy::parse("stock_managed"),
        Some(InventoryPolicy::StockManaged)
    );
    assert_eq!(
        InventoryPolicy::parse("non_stock_managed"),
        Some(InventoryPolicy::NonStockManaged)
    );
    assert_eq!(InventoryPolicy::parse("backorder_allowed"), None);
    assert_eq!(InventoryPolicy::StockManaged.as_str(), "stock_managed");
    assert_eq!(
        InventoryPolicy::NonStockManaged.as_str(),
        "non_stock_managed"
    );

    let reconstituted = SellableItem::reconstitute(
        SellableItemId::new(),
        ProductId::new(),
        Some("  X-1 ".to_owned()),
        money(),
        Vec::new(),
        SellableItemStatus::Active,
        InventoryPolicy::NonStockManaged,
        7,
        now(),
        later(),
    )
    .unwrap();
    assert_eq!(reconstituted.sync_seq(), 7);
    assert_eq!(reconstituted.sku().map(Sku::as_str), Some("X-1"));

    // A draft can never carry a synchronization sequence.
    assert_eq!(
        SellableItem::reconstitute(
            SellableItemId::new(),
            ProductId::new(),
            None,
            money(),
            Vec::new(),
            SellableItemStatus::Draft,
            InventoryPolicy::StockManaged,
            1,
            now(),
            now(),
        ),
        Err(SellableItemError::InvalidSyncSequence)
    );

    // An active item must have been activated at least once.
    assert_eq!(
        SellableItem::reconstitute(
            SellableItemId::new(),
            ProductId::new(),
            None,
            money(),
            Vec::new(),
            SellableItemStatus::Active,
            InventoryPolicy::StockManaged,
            0,
            now(),
            now(),
        ),
        Err(SellableItemError::InvalidSyncSequence)
    );

    // Archived is valid with sequence 0 (archived before
    // activation) and with a positive sequence (ever activated).
    for sync_seq in [0, 3] {
        let archived = SellableItem::reconstitute(
            SellableItemId::new(),
            ProductId::new(),
            None,
            money(),
            Vec::new(),
            SellableItemStatus::Archived,
            InventoryPolicy::StockManaged,
            sync_seq,
            now(),
            now(),
        )
        .unwrap();
        assert_eq!(archived.sync_seq(), sync_seq);
        assert_eq!(archived.status(), SellableItemStatus::Archived);
    }
}

#[test]
fn should_reject_operation_timestamps_before_the_last_update() {
    let mut created = item(None, Vec::new()).unwrap();
    let earlier = now() - chrono::Duration::seconds(1);

    assert_eq!(
        created.activate(earlier),
        Err(SellableItemError::InvalidOperationTimestamp)
    );
    assert_eq!(created.status(), SellableItemStatus::Draft);

    assert_eq!(
        SellableItem::reconstitute(
            SellableItemId::new(),
            ProductId::new(),
            None,
            money(),
            Vec::new(),
            SellableItemStatus::Draft,
            InventoryPolicy::StockManaged,
            0,
            later(),
            now(),
        ),
        Err(SellableItemError::InvalidStoredTimestamps)
    );
}

#[test]
fn should_allow_price_and_sku_changes_like_product_variant() {
    let mut created = item(None, Vec::new()).unwrap();

    created
        .change_price(Money::new(250, "USD").unwrap(), later())
        .unwrap();
    assert_eq!(created.price().amount_minor(), 250);
    assert_eq!(created.price().currency().as_str(), "USD");

    created
        .change_sku(Some("  NEW-SKU ".to_owned()), later())
        .unwrap();
    assert_eq!(created.sku().map(Sku::as_str), Some("NEW-SKU"));
}

#[test]
fn successful_mutations_update_updated_at() {
    let t1 = now() + chrono::Duration::seconds(10);
    let t2 = now() + chrono::Duration::seconds(20);
    let t3 = now() + chrono::Duration::seconds(30);
    let t4 = now() + chrono::Duration::seconds(40);

    let mut created = item(None, Vec::new()).unwrap();
    assert_eq!(created.updated_at(), now());

    created.change_price(money(), t1).unwrap();
    assert_eq!(created.updated_at(), t1);

    created.change_sku(Some("S-1".to_owned()), t2).unwrap();
    assert_eq!(created.updated_at(), t2);

    created.activate(t3).unwrap();
    assert_eq!(created.updated_at(), t3);

    created.archive(t4).unwrap();
    assert_eq!(created.updated_at(), t4);
    assert_eq!(created.created_at(), now(), "created_at never moves");
}

#[test]
fn backward_timestamps_are_rejected_by_every_mutation() {
    let earlier = now() - chrono::Duration::seconds(1);
    let attribute_id = AttributeId::new();

    let mut created = item(None, Vec::new()).unwrap();
    assert_eq!(
        created.change_price(money(), earlier),
        Err(SellableItemError::InvalidOperationTimestamp)
    );
    assert_eq!(
        created.change_sku(None, earlier),
        Err(SellableItemError::InvalidOperationTimestamp)
    );
    assert_eq!(
        created.set_combination(
            vec![option(attribute_id, AttributeOptionId::new())],
            earlier
        ),
        Err(SellableItemError::InvalidOperationTimestamp)
    );
    assert_eq!(
        created.archive(earlier),
        Err(SellableItemError::InvalidOperationTimestamp)
    );

    created.activate(later()).unwrap();
    assert_eq!(
        created.archive(earlier),
        Err(SellableItemError::InvalidOperationTimestamp)
    );

    created.archive(later()).unwrap();
    assert_eq!(
        created.restore(earlier),
        Err(SellableItemError::InvalidOperationTimestamp)
    );
}

#[test]
fn failed_mutations_leave_the_aggregate_unchanged() {
    let earlier = now() - chrono::Duration::seconds(1);
    let mut created = item(
        Some("KEEP".to_owned()),
        vec![option(AttributeId::new(), AttributeOptionId::new())],
    )
    .unwrap();
    let snapshot = created.clone();

    // Backward timestamps.
    assert!(created.change_price(money(), earlier).is_err());
    assert!(created.change_sku(None, earlier).is_err());
    assert!(created.activate(earlier).is_err());
    assert_eq!(created, snapshot);

    // Invalid values.
    assert!(created.change_sku(Some("a".repeat(65)), later()).is_err());
    let attribute_id = AttributeId::new();
    assert!(
        created
            .set_combination(
                vec![
                    option(attribute_id, AttributeOptionId::new()),
                    option(attribute_id, AttributeOptionId::new()),
                ],
                later()
            )
            .is_err()
    );
    assert_eq!(created, snapshot);

    // Invalid transitions.
    assert!(created.restore(later()).is_err());
    assert_eq!(created, snapshot);

    created.activate(later()).unwrap();
    let active_snapshot = created.clone();
    assert!(created.activate(later()).is_err());
    assert!(created.set_combination(Vec::new(), later()).is_err());
    assert_eq!(created, active_snapshot);
}

use chrono::{Duration, TimeZone, Utc};

use super::{
    BuyerId, BuyerSnapshot, CurrencyCode, Money, Order, OrderDomainError, OrderId, OrderItem,
    OrderItemId, OrderNumber, OrderStatus, ProductId, ProductVariantId, ShippingAddressSnapshot,
};

fn now() -> chrono::DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 31, 12, 0, 0).unwrap()
}

fn buyer() -> BuyerSnapshot {
    BuyerSnapshot::new(
        " Ada ",
        " Lovelace ",
        " +1 202 555 0100 ",
        Some(" ADA@example.com ".to_owned()),
    )
    .unwrap()
}

fn address(latitude: Option<f64>, longitude: Option<f64>) -> ShippingAddressSnapshot {
    ShippingAddressSnapshot::new(
        "Ada Lovelace",
        "+1 202 555 0100",
        "US",
        Some("Virginia".to_owned()),
        "Ashburn",
        Some("20147".to_owned()),
        "123 Main Street",
        None,
        latitude,
        longitude,
    )
    .unwrap()
}

fn item(
    id: OrderItemId,
    product_id: ProductId,
    variant_id: Option<ProductVariantId>,
    quantity: i64,
    unit_price_minor: i64,
) -> OrderItem {
    OrderItem::new(
        id,
        product_id,
        variant_id,
        Some(" SKU-1 ".to_owned()),
        " Product snapshot ",
        quantity,
        Money::new(unit_price_minor, CurrencyCode::new("USD").unwrap()).unwrap(),
    )
    .unwrap()
}

fn order(items: Vec<OrderItem>, expires_at: Option<chrono::DateTime<Utc>>) -> Order {
    Order::create(
        OrderId::new(),
        OrderNumber::new("ORD-2026-000001").unwrap(),
        BuyerId::new(),
        buyer(),
        address(None, None),
        items,
        CurrencyCode::new("usd").unwrap(),
        expires_at,
        now(),
    )
    .unwrap()
}

#[test]
fn creates_pending_order_with_contact_address_and_purchase_snapshots() {
    let buyer_id = BuyerId::new();
    let order = Order::create(
        OrderId::new(),
        OrderNumber::new("ORD-2026-000001").unwrap(),
        buyer_id,
        buyer(),
        address(Some(39.0438), Some(-77.4874)),
        vec![item(OrderItemId::new(), ProductId::new(), None, 2, 1_250)],
        CurrencyCode::new("usd").unwrap(),
        Some(now() + Duration::minutes(15)),
        now(),
    )
    .unwrap();

    assert_eq!(order.buyer_id(), buyer_id);
    assert_eq!(order.status(), OrderStatus::PendingPayment);
    assert_eq!(order.subtotal_minor(), 2_500);
    assert_eq!(order.total_minor(), 2_500);
    assert_eq!(order.total_quantity(), 2);
    assert_eq!(order.currency().as_str(), "USD");
    assert_eq!(order.buyer().first_name(), "Ada");
    assert_eq!(order.buyer().last_name(), "Lovelace");
    assert_eq!(order.buyer().phone(), "+1 202 555 0100");
    assert_eq!(order.buyer().email(), Some("ada@example.com"));
    assert!(
        order
            .shipping_address()
            .latitude()
            .is_some_and(|value| (value - 39.0438).abs() < 1e-7)
    );
    assert!(
        order
            .shipping_address()
            .longitude()
            .is_some_and(|value| (value + 77.4874).abs() < 1e-7)
    );
    assert_eq!(order.items()[0].title_snapshot(), "Product snapshot");
    assert_eq!(order.items()[0].sku_snapshot(), Some("SKU-1"));
}

#[test]
fn buyer_email_is_optional_but_name_and_phone_are_required() {
    assert!(BuyerSnapshot::new("Ada", "Lovelace", "123456", None).is_ok());
    assert_eq!(
        BuyerSnapshot::new("", "Lovelace", "123456", None),
        Err(OrderDomainError::InvalidBuyerName)
    );
    assert_eq!(
        BuyerSnapshot::new("Ada", "", "123456", None),
        Err(OrderDomainError::InvalidBuyerName)
    );
    assert_eq!(
        BuyerSnapshot::new("Ada", "Lovelace", " ", None),
        Err(OrderDomainError::InvalidBuyerPhone)
    );
    assert_eq!(
        BuyerSnapshot::new("Ada", "Lovelace", "123456", Some("bad-email".to_owned())),
        Err(OrderDomainError::InvalidBuyerEmail)
    );
}

#[test]
fn coordinates_are_optional_but_must_be_a_valid_pair() {
    assert!(address(None, None).latitude().is_none());
    assert!(
        ShippingAddressSnapshot::new(
            "Ada",
            "123456",
            "US",
            None,
            "Ashburn",
            None,
            "Street",
            None,
            Some(39.0),
            None
        )
        .is_err()
    );
    assert!(
        ShippingAddressSnapshot::new(
            "Ada",
            "123456",
            "US",
            None,
            "Ashburn",
            None,
            "Street",
            None,
            Some(91.0),
            Some(0.0)
        )
        .is_err()
    );
    assert!(
        ShippingAddressSnapshot::new(
            "Ada",
            "123456",
            "US",
            None,
            "Ashburn",
            None,
            "Street",
            None,
            Some(39.0),
            Some(-77.0)
        )
        .is_ok()
    );
}

#[test]
fn rejects_empty_orders_and_currency_mismatch() {
    let empty = Order::create(
        OrderId::new(),
        OrderNumber::new("ORD-1").unwrap(),
        BuyerId::new(),
        buyer(),
        address(None, None),
        vec![],
        CurrencyCode::new("USD").unwrap(),
        None,
        now(),
    );
    assert_eq!(empty, Err(OrderDomainError::OrderMustHaveItems));

    let eur_item = OrderItem::new(
        OrderItemId::new(),
        ProductId::new(),
        None,
        None,
        "Euro item",
        1,
        Money::new(100, CurrencyCode::new("EUR").unwrap()).unwrap(),
    )
    .unwrap();
    let mismatch = Order::create(
        OrderId::new(),
        OrderNumber::new("ORD-2").unwrap(),
        BuyerId::new(),
        buyer(),
        address(None, None),
        vec![eur_item],
        CurrencyCode::new("USD").unwrap(),
        None,
        now(),
    );
    assert_eq!(mismatch, Err(OrderDomainError::CurrencyMismatch));
}

#[test]
fn rejects_duplicate_sellable_items_and_quantity_overflow() {
    let product_id = ProductId::new();
    let duplicate = Order::create(
        OrderId::new(),
        OrderNumber::new("ORD-3").unwrap(),
        BuyerId::new(),
        buyer(),
        address(None, None),
        vec![
            item(OrderItemId::new(), product_id, None, 1, 100),
            item(OrderItemId::new(), product_id, None, 1, 100),
        ],
        CurrencyCode::new("USD").unwrap(),
        None,
        now(),
    );
    assert_eq!(duplicate, Err(OrderDomainError::DuplicateOrderItem));

    let overflow = Order::create(
        OrderId::new(),
        OrderNumber::new("ORD-4").unwrap(),
        BuyerId::new(),
        buyer(),
        address(None, None),
        vec![
            item(OrderItemId::new(), ProductId::new(), None, i64::MAX, 0),
            item(OrderItemId::new(), ProductId::new(), None, 1, 0),
        ],
        CurrencyCode::new("USD").unwrap(),
        None,
        now(),
    );
    assert_eq!(overflow, Err(OrderDomainError::MoneyOverflow));
}

#[test]
fn reconstitutes_persisted_order_and_rejects_corrupt_totals() {
    let buyer_id = BuyerId::new();
    let item = item(OrderItemId::new(), ProductId::new(), None, 2, 1250);
    let order = Order::reconstitute(
        OrderId::new(),
        OrderNumber::new("ORD-2026-000002").unwrap(),
        buyer_id,
        OrderStatus::PendingPayment,
        buyer(),
        address(Some(39.0), Some(-77.0)),
        vec![item],
        CurrencyCode::new("USD").unwrap(),
        2500,
        2500,
        2,
        None,
        now(),
        now(),
    )
    .unwrap();
    assert_eq!(order.buyer_id(), buyer_id);
    assert_eq!(order.total_minor(), 2500);

    let corrupt = Order::reconstitute(
        order.id(),
        order.number().clone(),
        buyer_id,
        OrderStatus::PendingPayment,
        buyer(),
        address(None, None),
        order.items().to_vec(),
        CurrencyCode::new("USD").unwrap(),
        999,
        999,
        2,
        None,
        now(),
        now(),
    );
    assert_eq!(corrupt, Err(OrderDomainError::InvalidAggregateTotals));
}

#[test]
fn confirms_then_tracks_partial_and_complete_fulfillment() {
    let first_id = OrderItemId::new();
    let second_id = OrderItemId::new();
    let mut order = order(
        vec![
            item(first_id, ProductId::new(), None, 3, 100),
            item(
                second_id,
                ProductId::new(),
                Some(ProductVariantId::new()),
                2,
                250,
            ),
        ],
        None,
    );
    order.confirm_payment(now()).unwrap();
    assert_eq!(order.status(), OrderStatus::Confirmed);
    order
        .start_processing(now() + Duration::seconds(1))
        .unwrap();
    assert_eq!(order.status(), OrderStatus::Processing);
    order
        .record_fulfillment(first_id, 2, now() + Duration::seconds(2))
        .unwrap();
    assert_eq!(order.status(), OrderStatus::PartiallyFulfilled);
    assert_eq!(order.fulfilled_quantity(), 2);
    assert_eq!(order.items()[0].remaining_quantity(), 1);
    order
        .record_fulfillment(first_id, 1, now() + Duration::seconds(3))
        .unwrap();
    order
        .record_fulfillment(second_id, 2, now() + Duration::seconds(4))
        .unwrap();
    assert_eq!(order.status(), OrderStatus::Fulfilled);
    assert!(order.status().is_terminal());
    assert_eq!(order.fulfilled_quantity(), 5);
}

#[test]
fn cancellation_is_rejected_after_any_fulfillment() {
    let item_id = OrderItemId::new();
    let mut order = order(vec![item(item_id, ProductId::new(), None, 2, 100)], None);
    order.confirm_payment(now()).unwrap();
    order
        .record_fulfillment(item_id, 1, now() + Duration::seconds(1))
        .unwrap();
    assert_eq!(
        order.cancel(now() + Duration::seconds(2)),
        Err(OrderDomainError::OrderCannotBeCancelledAfterFulfillment)
    );
    assert_eq!(order.status(), OrderStatus::PartiallyFulfilled);
}

#[test]
fn expires_only_after_the_reservation_deadline() {
    let deadline = now() + Duration::minutes(10);
    let mut order = order(
        vec![item(OrderItemId::new(), ProductId::new(), None, 1, 100)],
        Some(deadline),
    );
    assert_eq!(
        order.expire(deadline - Duration::seconds(1)),
        Err(OrderDomainError::InvalidStatusTransition)
    );
    order.expire(deadline).unwrap();
    assert_eq!(order.status(), OrderStatus::Expired);
    assert!(order.status().is_terminal());
}

#[test]
fn rejects_out_of_order_timestamps_and_invalid_lifecycle_transitions() {
    let mut order = order(
        vec![item(OrderItemId::new(), ProductId::new(), None, 1, 100)],
        None,
    );
    assert_eq!(
        order.confirm_payment(now() - Duration::seconds(1)),
        Err(OrderDomainError::InvalidTimestamps)
    );
    assert_eq!(
        order.start_processing(now()),
        Err(OrderDomainError::InvalidStatusTransition)
    );
    order.cancel(now()).unwrap();
    assert_eq!(
        order.confirm_payment(now() + Duration::seconds(1)),
        Err(OrderDomainError::InvalidStatusTransition)
    );
}

#[test]
fn money_uses_checked_integer_arithmetic() {
    let money = Money::new(i64::MAX, CurrencyCode::new("USD").unwrap()).unwrap();
    assert_eq!(money.checked_mul(2), Err(OrderDomainError::MoneyOverflow));
    assert_eq!(
        money.checked_add(&Money::new(1, CurrencyCode::new("USD").unwrap()).unwrap()),
        Err(OrderDomainError::MoneyOverflow)
    );
}

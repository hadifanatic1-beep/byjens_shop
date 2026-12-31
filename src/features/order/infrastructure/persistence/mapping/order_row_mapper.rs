use crate::features::order::{
    domain::{
        BuyerId, BuyerSnapshot, CurrencyCode, Money, Order, OrderDomainError, OrderId, OrderItem,
        OrderItemId, OrderNumber, OrderStatus, ProductId, ProductVariantId,
        ShippingAddressSnapshot,
    },
    infrastructure::persistence::models::{OrderItemRow, OrderRow},
};

pub(in crate::features::order::infrastructure::persistence) fn map_order_rows(
    row: OrderRow,
    item_rows: Vec<OrderItemRow>,
) -> Result<Order, String> {
    let status = OrderStatus::parse(&row.status)
        .ok_or_else(|| format!("unknown order status: {}", row.status))?;
    let currency = CurrencyCode::new(row.currency).map_err(domain_error)?;
    let buyer = BuyerSnapshot::new(
        row.buyer_first_name,
        row.buyer_last_name,
        row.buyer_phone,
        row.buyer_email,
    )
    .map_err(domain_error)?;
    let address = ShippingAddressSnapshot::new(
        row.recipient_name,
        row.recipient_phone,
        row.shipping_country,
        row.shipping_region,
        row.shipping_city,
        row.shipping_postal_code,
        row.shipping_address_line_1,
        row.shipping_address_line_2,
        row.shipping_latitude_e7
            .map(|value| f64::from(value) / 10_000_000.0),
        row.shipping_longitude_e7
            .map(|value| f64::from(value) / 10_000_000.0),
    )
    .map_err(domain_error)?;

    let mut items = Vec::with_capacity(item_rows.len());
    for item_row in item_rows {
        if item_row.order_id != row.id {
            return Err("order item row references a different order".to_owned());
        }

        let unit_price =
            Money::new(item_row.unit_price_minor, currency.clone()).map_err(domain_error)?;
        let item = OrderItem::reconstitute(
            OrderItemId::from_uuid(item_row.id),
            ProductId::from_uuid(item_row.product_id),
            item_row.variant_id.map(ProductVariantId::from_uuid),
            item_row.sku_snapshot,
            item_row.title_snapshot,
            item_row.quantity,
            item_row.fulfilled_quantity,
            unit_price,
        )
        .map_err(domain_error)?;
        if item.line_total().amount_minor() != item_row.line_total_minor {
            return Err(
                "stored order-item line total does not match quantity × unit price".to_owned(),
            );
        }
        items.push(item);
    }

    Order::reconstitute(
        OrderId::from_uuid(row.id),
        OrderNumber::new(row.number).map_err(|error| error.to_string())?,
        BuyerId::from_uuid(row.buyer_user_id),
        status,
        buyer,
        address,
        items,
        currency,
        row.subtotal_minor,
        row.total_minor,
        row.total_quantity,
        row.reservation_expires_at,
        row.created_at,
        row.updated_at,
    )
    .map_err(domain_error)
}

fn domain_error(error: OrderDomainError) -> String {
    error.to_string()
}

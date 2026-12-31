use chrono::{DateTime, Utc};

use super::{
    buyer_snapshot::BuyerSnapshot,
    error::OrderDomainError,
    money::{CurrencyCode, Money},
    order_item::OrderItem,
    order_status::OrderStatus,
    shipping_address_snapshot::ShippingAddressSnapshot,
    value_objects::{OrderId, OrderItemId, OrderNumber},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Order {
    id: OrderId,
    number: OrderNumber,
    status: OrderStatus,
    buyer: BuyerSnapshot,
    shipping_address: Option<ShippingAddressSnapshot>,
    items: Vec<OrderItem>,
    currency: CurrencyCode,
    subtotal_minor: i64,
    total_minor: i64,
    total_quantity: i64,
    reservation_expires_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl Order {
    #[allow(clippy::too_many_arguments)]
    pub fn create(
        id: OrderId,
        number: OrderNumber,
        buyer: BuyerSnapshot,
        shipping_address: Option<ShippingAddressSnapshot>,
        items: Vec<OrderItem>,
        currency: CurrencyCode,
        reservation_expires_at: Option<DateTime<Utc>>,
        now: DateTime<Utc>,
    ) -> std::result::Result<Self, OrderDomainError> {
        if items.is_empty() {
            return Err(OrderDomainError::OrderMustHaveItems);
        }
        if reservation_expires_at.is_some_and(|deadline| deadline <= now) {
            return Err(OrderDomainError::InvalidReservationExpiry);
        }

        let mut subtotal = Money::new(0, currency.clone())?;
        let mut total_quantity = 0_i64;

        for (index, item) in items.iter().enumerate() {
            if item.unit_price().currency() != &currency {
                return Err(OrderDomainError::CurrencyMismatch);
            }
            if items[..index].iter().any(|existing| {
                existing.product_id() == item.product_id()
                    && existing.variant_id() == item.variant_id()
            }) {
                return Err(OrderDomainError::DuplicateOrderItem);
            }

            subtotal = subtotal.checked_add(item.line_total())?;
            total_quantity = total_quantity
                .checked_add(item.quantity())
                .ok_or(OrderDomainError::MoneyOverflow)?;
        }

        Ok(Self {
            id,
            number,
            status: OrderStatus::PendingPayment,
            buyer,
            shipping_address,
            items,
            currency,
            subtotal_minor: subtotal.amount_minor(),
            total_minor: subtotal.amount_minor(),
            total_quantity,
            reservation_expires_at,
            created_at: now,
            updated_at: now,
        })
    }

    pub fn id(&self) -> OrderId {
        self.id
    }

    pub fn number(&self) -> &OrderNumber {
        &self.number
    }

    pub fn status(&self) -> OrderStatus {
        self.status
    }

    pub fn buyer(&self) -> &BuyerSnapshot {
        &self.buyer
    }

    pub fn shipping_address(&self) -> Option<&ShippingAddressSnapshot> {
        self.shipping_address.as_ref()
    }

    pub fn items(&self) -> &[OrderItem] {
        &self.items
    }

    pub fn currency(&self) -> &CurrencyCode {
        &self.currency
    }

    pub fn subtotal_minor(&self) -> i64 {
        self.subtotal_minor
    }

    pub fn total_minor(&self) -> i64 {
        self.total_minor
    }

    pub fn reservation_expires_at(&self) -> Option<DateTime<Utc>> {
        self.reservation_expires_at
    }

    pub fn created_at(&self) -> DateTime<Utc> {
        self.created_at
    }

    pub fn updated_at(&self) -> DateTime<Utc> {
        self.updated_at
    }

    pub fn fulfilled_quantity(&self) -> i64 {
        self.items.iter().map(OrderItem::fulfilled_quantity).sum()
    }

    pub fn total_quantity(&self) -> i64 {
        self.total_quantity
    }

    pub fn confirm_payment(
        &mut self,
        now: DateTime<Utc>,
    ) -> std::result::Result<(), OrderDomainError> {
        self.ensure_timestamp(now)?;
        if self.status != OrderStatus::PendingPayment {
            return Err(OrderDomainError::InvalidStatusTransition);
        }

        self.status = OrderStatus::Confirmed;
        self.updated_at = now;
        Ok(())
    }

    pub fn start_processing(
        &mut self,
        now: DateTime<Utc>,
    ) -> std::result::Result<(), OrderDomainError> {
        self.ensure_timestamp(now)?;
        if self.status != OrderStatus::Confirmed {
            return Err(OrderDomainError::InvalidStatusTransition);
        }

        self.status = OrderStatus::Processing;
        self.updated_at = now;
        Ok(())
    }

    pub fn cancel(
        &mut self,
        now: DateTime<Utc>,
    ) -> std::result::Result<(), OrderDomainError> {
        self.ensure_timestamp(now)?;
        if self.fulfilled_quantity() > 0 || self.status == OrderStatus::PartiallyFulfilled {
            return Err(OrderDomainError::OrderCannotBeCancelledAfterFulfillment);
        }
        if !matches!(
            self.status,
            OrderStatus::PendingPayment | OrderStatus::Confirmed | OrderStatus::Processing
        ) {
            return Err(OrderDomainError::InvalidStatusTransition);
        }

        self.status = OrderStatus::Cancelled;
        self.updated_at = now;
        Ok(())
    }

    pub fn expire(
        &mut self,
        now: DateTime<Utc>,
    ) -> std::result::Result<(), OrderDomainError> {
        self.ensure_timestamp(now)?;
        if self.status != OrderStatus::PendingPayment {
            return Err(OrderDomainError::InvalidStatusTransition);
        }

        let deadline = self
            .reservation_expires_at
            .ok_or(OrderDomainError::InvalidReservationExpiry)?;
        if deadline > now {
            return Err(OrderDomainError::InvalidStatusTransition);
        }

        self.status = OrderStatus::Expired;
        self.updated_at = now;
        Ok(())
    }

    pub fn record_fulfillment(
        &mut self,
        item_id: OrderItemId,
        quantity: i64,
        now: DateTime<Utc>,
    ) -> std::result::Result<(), OrderDomainError> {
        self.ensure_timestamp(now)?;
        if !matches!(
            self.status,
            OrderStatus::Confirmed | OrderStatus::Processing | OrderStatus::PartiallyFulfilled
        ) {
            return Err(OrderDomainError::InvalidStatusTransition);
        }

        let item = self
            .items
            .iter_mut()
            .find(|item| item.id() == item_id)
            .ok_or(OrderDomainError::OrderItemNotFound)?;
        item.record_fulfillment(quantity)?;

        if self.items.iter().all(|item| item.remaining_quantity() == 0) {
            self.status = OrderStatus::Fulfilled;
        } else {
            self.status = OrderStatus::PartiallyFulfilled;
        }

        self.updated_at = now;
        Ok(())
    }

    fn ensure_timestamp(
        &self,
        now: DateTime<Utc>,
    ) -> std::result::Result<(), OrderDomainError> {
        if now < self.updated_at {
            return Err(OrderDomainError::InvalidTimestamps);
        }
        Ok(())
    }
}

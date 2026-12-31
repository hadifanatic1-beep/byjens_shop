use chrono::{DateTime, Utc};
use uuid::Uuid;

use super::{
    error::InventoryDomainError,
    value_objects::{InventoryItemId, StockReservationId, WarehouseId},
};

/// A validated external reference kind (for example, "sales_order").
/// It deliberately has no dependency on another feature's domain model.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ReservationReferenceType(String);

impl ReservationReferenceType {
    pub fn new(value: impl Into<String>) -> Result<Self, InventoryDomainError> {
        let value = value.into();
        let valid = !value.is_empty()
            && value.len() <= 48
            && value.as_bytes()[0].is_ascii_lowercase()
            && value
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
            && !value.contains("__")
            && !value.ends_with('_');
        if !valid {
            return Err(InventoryDomainError::InvalidReservationReferenceType);
        }
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StockReservationStatus {
    Active,
    Fulfilled,
    Released,
    Expired,
    Closed,
}

impl StockReservationStatus {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Fulfilled => "fulfilled",
            Self::Released => "released",
            Self::Expired => "expired",
            Self::Closed => "closed",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "active" => Some(Self::Active),
            "fulfilled" => Some(Self::Fulfilled),
            "released" => Some(Self::Released),
            "expired" => Some(Self::Expired),
            "closed" => Some(Self::Closed),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReservationEventKind {
    Reserved,
    PartiallyFulfilled,
    Fulfilled,
    PartiallyReleased,
    Released,
    Expired,
    Closed,
}

impl ReservationEventKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Reserved => "reserved",
            Self::PartiallyFulfilled => "partially_fulfilled",
            Self::Fulfilled => "fulfilled",
            Self::PartiallyReleased => "partially_released",
            Self::Released => "released",
            Self::Expired => "expired",
            Self::Closed => "closed",
        }
    }
}

/// A command result describing the event to append to the immutable history.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReservationTransition {
    kind: ReservationEventKind,
    quantity: i64,
    remaining_quantity: i64,
}

impl ReservationTransition {
    pub fn kind(self) -> ReservationEventKind {
        self.kind
    }

    pub fn quantity(self) -> i64 {
        self.quantity
    }

    pub fn remaining_quantity(self) -> i64 {
        self.remaining_quantity
    }
}

/// Inventory-owned reservation for one item/warehouse pair.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StockReservation {
    id: StockReservationId,
    inventory_item_id: InventoryItemId,
    warehouse_id: WarehouseId,
    reference_type: ReservationReferenceType,
    reference_id: Uuid,
    idempotency_key: Uuid,
    quantity: i64,
    fulfilled_quantity: i64,
    released_quantity: i64,
    expired_quantity: i64,
    status: StockReservationStatus,
    expires_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl StockReservation {
    #[allow(clippy::too_many_arguments)]
    pub fn create(
        id: StockReservationId,
        inventory_item_id: InventoryItemId,
        warehouse_id: WarehouseId,
        reference_type: ReservationReferenceType,
        reference_id: Uuid,
        idempotency_key: Uuid,
        quantity: i64,
        expires_at: Option<DateTime<Utc>>,
        now: DateTime<Utc>,
    ) -> Result<(Self, ReservationTransition), InventoryDomainError> {
        let reservation = Self::reconstitute(
            id,
            inventory_item_id,
            warehouse_id,
            reference_type,
            reference_id,
            idempotency_key,
            quantity,
            0,
            0,
            0,
            StockReservationStatus::Active,
            expires_at,
            now,
            now,
        )?;
        Ok((
            reservation,
            ReservationTransition {
                kind: ReservationEventKind::Reserved,
                quantity,
                remaining_quantity: quantity,
            },
        ))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn reconstitute(
        id: StockReservationId,
        inventory_item_id: InventoryItemId,
        warehouse_id: WarehouseId,
        reference_type: ReservationReferenceType,
        reference_id: Uuid,
        idempotency_key: Uuid,
        quantity: i64,
        fulfilled_quantity: i64,
        released_quantity: i64,
        expired_quantity: i64,
        status: StockReservationStatus,
        expires_at: Option<DateTime<Utc>>,
        created_at: DateTime<Utc>,
        updated_at: DateTime<Utc>,
    ) -> Result<Self, InventoryDomainError> {
        if quantity <= 0 {
            return Err(InventoryDomainError::InvalidReservationQuantity);
        }
        if fulfilled_quantity < 0 || released_quantity < 0 || expired_quantity < 0 {
            return Err(InventoryDomainError::InvalidReservationAccounting);
        }
        let accounted = fulfilled_quantity
            .checked_add(released_quantity)
            .and_then(|value| value.checked_add(expired_quantity))
            .ok_or(InventoryDomainError::InvalidReservationAccounting)?;
        if accounted > quantity {
            return Err(InventoryDomainError::InvalidReservationAccounting);
        }
        if created_at > updated_at || expires_at.is_some_and(|expires| expires <= created_at) {
            return Err(InventoryDomainError::InvalidReservationTimestamps);
        }

        let expected_status = Self::derive_status(
            quantity,
            fulfilled_quantity,
            released_quantity,
            expired_quantity,
        );
        if status != expected_status {
            return Err(InventoryDomainError::InvalidReservationStatus);
        }

        Ok(Self {
            id,
            inventory_item_id,
            warehouse_id,
            reference_type,
            reference_id,
            idempotency_key,
            quantity,
            fulfilled_quantity,
            released_quantity,
            expired_quantity,
            status,
            expires_at,
            created_at,
            updated_at,
        })
    }

    pub fn fulfill(
        &mut self,
        quantity: i64,
        now: DateTime<Utc>,
    ) -> Result<ReservationTransition, InventoryDomainError> {
        self.ensure_active(now)?;
        self.ensure_positive_quantity(quantity)?;
        if quantity > self.remaining_quantity() {
            return Err(InventoryDomainError::ReservationQuantityExceeded);
        }
        self.fulfilled_quantity += quantity;
        self.updated_at = now;
        self.refresh_status();
        let kind = if self.remaining_quantity() == 0 {
            if self.status == StockReservationStatus::Closed {
                ReservationEventKind::Closed
            } else {
                ReservationEventKind::Fulfilled
            }
        } else {
            ReservationEventKind::PartiallyFulfilled
        };
        Ok(ReservationTransition {
            kind,
            quantity,
            remaining_quantity: self.remaining_quantity(),
        })
    }

    pub fn release(
        &mut self,
        quantity: i64,
        now: DateTime<Utc>,
    ) -> Result<ReservationTransition, InventoryDomainError> {
        self.ensure_active(now)?;
        self.ensure_positive_quantity(quantity)?;
        if quantity > self.remaining_quantity() {
            return Err(InventoryDomainError::ReservationQuantityExceeded);
        }
        self.released_quantity += quantity;
        self.updated_at = now;
        self.refresh_status();
        let kind = if self.remaining_quantity() == 0 {
            if self.status == StockReservationStatus::Closed {
                ReservationEventKind::Closed
            } else {
                ReservationEventKind::Released
            }
        } else {
            ReservationEventKind::PartiallyReleased
        };
        Ok(ReservationTransition {
            kind,
            quantity,
            remaining_quantity: self.remaining_quantity(),
        })
    }

    pub fn expire(
        &mut self,
        now: DateTime<Utc>,
    ) -> Result<ReservationTransition, InventoryDomainError> {
        if self.status != StockReservationStatus::Active {
            return Err(InventoryDomainError::ReservationNotActive);
        }
        let expires_at = self
            .expires_at
            .ok_or(InventoryDomainError::ReservationHasNoExpiry)?;
        if expires_at > now {
            return Err(InventoryDomainError::ReservationNotYetExpired);
        }
        let quantity = self.remaining_quantity();
        if quantity == 0 {
            return Err(InventoryDomainError::ReservationNotActive);
        }
        self.expired_quantity += quantity;
        self.updated_at = now;
        self.refresh_status();
        Ok(ReservationTransition {
            kind: ReservationEventKind::Expired,
            quantity,
            remaining_quantity: 0,
        })
    }

    fn ensure_active(&self, now: DateTime<Utc>) -> Result<(), InventoryDomainError> {
        if self.status != StockReservationStatus::Active {
            return Err(InventoryDomainError::ReservationNotActive);
        }
        if self.expires_at.is_some_and(|expires| expires <= now) {
            return Err(InventoryDomainError::ReservationHasExpired);
        }
        Ok(())
    }

    fn ensure_positive_quantity(&self, quantity: i64) -> Result<(), InventoryDomainError> {
        if quantity <= 0 {
            return Err(InventoryDomainError::InvalidReservationQuantity);
        }
        Ok(())
    }

    fn refresh_status(&mut self) {
        self.status = Self::derive_status(
            self.quantity,
            self.fulfilled_quantity,
            self.released_quantity,
            self.expired_quantity,
        );
    }

    fn derive_status(
        quantity: i64,
        fulfilled: i64,
        released: i64,
        expired: i64,
    ) -> StockReservationStatus {
        if fulfilled + released + expired < quantity {
            StockReservationStatus::Active
        } else if expired > 0 {
            StockReservationStatus::Expired
        } else if fulfilled == quantity {
            StockReservationStatus::Fulfilled
        } else if released == quantity {
            StockReservationStatus::Released
        } else {
            StockReservationStatus::Closed
        }
    }

    pub fn id(&self) -> StockReservationId {
        self.id
    }
    pub fn inventory_item_id(&self) -> InventoryItemId {
        self.inventory_item_id
    }
    pub fn warehouse_id(&self) -> WarehouseId {
        self.warehouse_id
    }
    pub fn reference_type(&self) -> &ReservationReferenceType {
        &self.reference_type
    }
    pub fn reference_id(&self) -> Uuid {
        self.reference_id
    }
    pub fn idempotency_key(&self) -> Uuid {
        self.idempotency_key
    }
    pub fn quantity(&self) -> i64 {
        self.quantity
    }
    pub fn fulfilled_quantity(&self) -> i64 {
        self.fulfilled_quantity
    }
    pub fn released_quantity(&self) -> i64 {
        self.released_quantity
    }
    pub fn expired_quantity(&self) -> i64 {
        self.expired_quantity
    }
    pub fn remaining_quantity(&self) -> i64 {
        self.quantity - self.fulfilled_quantity - self.released_quantity - self.expired_quantity
    }
    pub fn status(&self) -> StockReservationStatus {
        self.status
    }
    pub fn expires_at(&self) -> Option<DateTime<Utc>> {
        self.expires_at
    }
    pub fn created_at(&self) -> DateTime<Utc> {
        self.created_at
    }
    pub fn updated_at(&self) -> DateTime<Utc> {
        self.updated_at
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Duration;

    fn reservation(expires_at: Option<DateTime<Utc>>) -> StockReservation {
        let now = Utc::now();
        StockReservation::create(
            StockReservationId::new(),
            InventoryItemId::new(),
            WarehouseId::new(),
            ReservationReferenceType::new("sales_order").unwrap(),
            Uuid::new_v4(),
            Uuid::new_v4(),
            10,
            expires_at,
            now,
        )
        .unwrap()
        .0
    }

    #[test]
    fn partial_fulfillment_then_release_closes_the_reservation() {
        let now = Utc::now();
        let mut reservation = reservation(None);
        let fulfilled = reservation.fulfill(4, now).unwrap();
        assert_eq!(fulfilled.kind(), ReservationEventKind::PartiallyFulfilled);
        assert_eq!(reservation.remaining_quantity(), 6);

        let released = reservation.release(6, now).unwrap();
        assert_eq!(released.kind(), ReservationEventKind::Closed);
        assert_eq!(reservation.status(), StockReservationStatus::Closed);
        assert_eq!(reservation.fulfilled_quantity(), 4);
        assert_eq!(reservation.released_quantity(), 6);
    }

    #[test]
    fn expiry_consumes_only_the_remaining_reservation_quantity() {
        let now = Utc::now();
        let mut reservation = reservation(Some(now + Duration::minutes(5)));
        reservation.fulfill(3, now).unwrap();
        let expired = reservation.expire(now + Duration::minutes(5)).unwrap();
        assert_eq!(expired.quantity(), 7);
        assert_eq!(expired.remaining_quantity(), 0);
        assert_eq!(reservation.expired_quantity(), 7);
        assert_eq!(reservation.status(), StockReservationStatus::Expired);
    }

    #[test]
    fn cannot_fulfill_after_expiry_time_even_before_expiry_event_is_recorded() {
        let now = Utc::now();
        let mut reservation = reservation(Some(now + Duration::seconds(1)));
        assert_eq!(
            reservation.fulfill(1, now + Duration::seconds(1)),
            Err(InventoryDomainError::ReservationHasExpired)
        );
    }

    #[test]
    fn reference_type_must_be_lower_snake_case() {
        assert!(ReservationReferenceType::new("sales_order").is_ok());
        assert!(ReservationReferenceType::new("SalesOrder").is_err());
        assert!(ReservationReferenceType::new("sales__order").is_err());
    }
}

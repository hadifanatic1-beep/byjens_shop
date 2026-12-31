use chrono::{DateTime, Utc};
use uuid::Uuid;

use super::{
    error::InventoryDomainError,
    value_objects::{
        InventoryItemId, MovementReasonCode, MovementSourceType, StockMovementId, WarehouseId,
    },
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StockMovementType {
    Receipt,
    Issue,
    Adjustment,
    OpeningBalance,
}

impl StockMovementType {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Receipt => "receipt",
            Self::Issue => "issue",
            Self::Adjustment => "adjustment",
            Self::OpeningBalance => "opening_balance",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "receipt" => Some(Self::Receipt),
            "issue" => Some(Self::Issue),
            "adjustment" => Some(Self::Adjustment),
            "opening_balance" => Some(Self::OpeningBalance),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MovementSource {
    source_type: MovementSourceType,
    source_id: Uuid,
}

impl MovementSource {
    pub fn new(source_type: MovementSourceType, source_id: Uuid) -> Self {
        Self {
            source_type,
            source_id,
        }
    }

    pub fn source_type(&self) -> &MovementSourceType {
        &self.source_type
    }

    pub fn source_id(&self) -> Uuid {
        self.source_id
    }
}

/// An immutable fact describing one change to on-hand stock.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StockMovement {
    id: StockMovementId,
    inventory_item_id: InventoryItemId,
    warehouse_id: WarehouseId,
    sequence: i64,
    movement_type: StockMovementType,
    quantity_delta: i64,
    quantity_before: i64,
    quantity_after: i64,
    reason_code: Option<MovementReasonCode>,
    idempotency_key: Uuid,
    source: Option<MovementSource>,
    recorded_at: DateTime<Utc>,
}

impl StockMovement {
    #[allow(clippy::too_many_arguments)]
    pub fn record(
        id: StockMovementId,
        inventory_item_id: InventoryItemId,
        warehouse_id: WarehouseId,
        sequence: i64,
        movement_type: StockMovementType,
        quantity_delta: i64,
        quantity_before: i64,
        reason_code: Option<MovementReasonCode>,
        idempotency_key: Uuid,
        source: Option<MovementSource>,
        recorded_at: DateTime<Utc>,
    ) -> Result<Self, InventoryDomainError> {
        if sequence <= 0 {
            return Err(InventoryDomainError::InvalidMovementSequence);
        }
        if quantity_delta == 0 {
            return Err(InventoryDomainError::ZeroMovementQuantity);
        }
        if quantity_before < 0 {
            return Err(InventoryDomainError::NegativeMovementBalance);
        }

        match movement_type {
            StockMovementType::Receipt if quantity_delta < 0 => {
                return Err(InventoryDomainError::InvalidMovementSign);
            }
            StockMovementType::Issue if quantity_delta > 0 => {
                return Err(InventoryDomainError::InvalidMovementSign);
            }
            StockMovementType::Adjustment if reason_code.is_none() => {
                return Err(InventoryDomainError::MovementReasonRequired);
            }
            StockMovementType::OpeningBalance
                if sequence != 1
                    || quantity_before != 0
                    || quantity_delta <= 0
                    || reason_code.as_ref().map(MovementReasonCode::as_str)
                        != Some("opening_balance") =>
            {
                return Err(InventoryDomainError::InvalidOpeningBalance);
            }
            _ => {}
        }

        let quantity_after = quantity_before
            .checked_add(quantity_delta)
            .ok_or(InventoryDomainError::MovementQuantityOverflow)?;
        if quantity_after < 0 {
            return Err(InventoryDomainError::NegativeMovementBalance);
        }

        Ok(Self {
            id,
            inventory_item_id,
            warehouse_id,
            sequence,
            movement_type,
            quantity_delta,
            quantity_before,
            quantity_after,
            reason_code,
            idempotency_key,
            source,
            recorded_at,
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub fn reconstitute(
        id: StockMovementId,
        inventory_item_id: InventoryItemId,
        warehouse_id: WarehouseId,
        sequence: i64,
        movement_type: StockMovementType,
        quantity_delta: i64,
        quantity_before: i64,
        quantity_after: i64,
        reason_code: Option<MovementReasonCode>,
        idempotency_key: Uuid,
        source: Option<MovementSource>,
        recorded_at: DateTime<Utc>,
    ) -> Result<Self, InventoryDomainError> {
        let movement = Self::record(
            id,
            inventory_item_id,
            warehouse_id,
            sequence,
            movement_type,
            quantity_delta,
            quantity_before,
            reason_code,
            idempotency_key,
            source,
            recorded_at,
        )?;
        if movement.quantity_after != quantity_after {
            return Err(InventoryDomainError::InconsistentMovementQuantities);
        }
        Ok(movement)
    }

    pub fn id(&self) -> StockMovementId {
        self.id
    }
    pub fn inventory_item_id(&self) -> InventoryItemId {
        self.inventory_item_id
    }
    pub fn warehouse_id(&self) -> WarehouseId {
        self.warehouse_id
    }
    pub fn sequence(&self) -> i64 {
        self.sequence
    }
    pub fn movement_type(&self) -> StockMovementType {
        self.movement_type
    }
    pub fn quantity_delta(&self) -> i64 {
        self.quantity_delta
    }
    pub fn quantity_before(&self) -> i64 {
        self.quantity_before
    }
    pub fn quantity_after(&self) -> i64 {
        self.quantity_after
    }
    pub fn reason_code(&self) -> Option<&MovementReasonCode> {
        self.reason_code.as_ref()
    }
    pub fn idempotency_key(&self) -> Uuid {
        self.idempotency_key
    }
    pub fn source(&self) -> Option<&MovementSource> {
        self.source.as_ref()
    }
    pub fn recorded_at(&self) -> DateTime<Utc> {
        self.recorded_at
    }
}

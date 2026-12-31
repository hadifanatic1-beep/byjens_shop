use chrono::{DateTime, Utc};

use crate::integrations::sellable_item::{
    SellableItemLifecycleEvent, SellableItemReference, SellableItemTransition,
};

use super::value_objects::InventoryItemId;

/// Inventory's record for a Product-owned sellable identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InventoryItemStatus {
    Active,
    Retired,
}

impl InventoryItemStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Retired => "retired",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "active" => Some(Self::Active),
            "retired" => Some(Self::Retired),
            _ => None,
        }
    }
}

/// One inventory item may have stock in many warehouses. The external
/// reference is opaque: Inventory neither imports Product's domain nor
/// owns the referenced entity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InventoryItem {
    id: InventoryItemId,
    sellable_item: SellableItemReference,
    created_at: DateTime<Utc>,
    status: InventoryItemStatus,
    lifecycle_revision: u8,
}

impl InventoryItem {
    pub fn create(
        id: InventoryItemId,
        sellable_item: SellableItemReference,
        created_at: DateTime<Utc>,
    ) -> Self {
        Self {
            id,
            sellable_item,
            created_at,
            status: InventoryItemStatus::Active,
            lifecycle_revision: 1,
        }
    }

    pub fn reconstitute(
        id: InventoryItemId,
        sellable_item: SellableItemReference,
        created_at: DateTime<Utc>,
    ) -> Self {
        Self::create(id, sellable_item, created_at)
    }

    pub fn reconstitute_with_lifecycle(
        id: InventoryItemId,
        sellable_item: SellableItemReference,
        created_at: DateTime<Utc>,
        status: InventoryItemStatus,
        lifecycle_revision: u8,
    ) -> Option<Self> {
        let valid = matches!(
            (status, lifecycle_revision),
            (InventoryItemStatus::Active, 1) | (InventoryItemStatus::Retired, 2)
        );
        valid.then_some(Self {
            id,
            sellable_item,
            created_at,
            status,
            lifecycle_revision,
        })
    }

    /// Applies a newer lifecycle event. Older/equal revisions are harmless
    /// no-ops, so delayed delivery cannot reactivate a retired identity.
    pub fn apply_lifecycle_event(&mut self, event: &SellableItemLifecycleEvent) -> bool {
        if event.schema_version != 1
            || event.reference != self.sellable_item
            || event.revision <= self.lifecycle_revision
        {
            return false;
        }

        let next = match (event.revision, event.transition) {
            (1, SellableItemTransition::Registered) => InventoryItemStatus::Active,
            (2, SellableItemTransition::Retired) => InventoryItemStatus::Retired,
            _ => return false,
        };

        self.status = next;
        self.lifecycle_revision = event.revision;
        true
    }

    pub fn create_from_lifecycle_event(
        id: InventoryItemId,
        event: &SellableItemLifecycleEvent,
    ) -> Option<Self> {
        if event.schema_version != 1 {
            return None;
        }

        let status = match (event.revision, event.transition) {
            (1, SellableItemTransition::Registered) => InventoryItemStatus::Active,
            (2, SellableItemTransition::Retired) => InventoryItemStatus::Retired,
            _ => return None,
        };

        Some(Self {
            id,
            sellable_item: event.reference,
            created_at: event.occurred_at,
            status,
            lifecycle_revision: event.revision,
        })
    }

    pub fn id(&self) -> InventoryItemId {
        self.id
    }
    pub fn sellable_item(&self) -> SellableItemReference {
        self.sellable_item
    }
    pub fn created_at(&self) -> DateTime<Utc> {
        self.created_at
    }
    pub fn status(&self) -> InventoryItemStatus {
        self.status
    }
    pub fn lifecycle_revision(&self) -> u8 {
        self.lifecycle_revision
    }
}

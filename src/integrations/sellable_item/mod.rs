//! Integration contract for Product-owned sellable identities.
//!
//! Inventory stores this opaque identity but does not import Product's
//! domain types or own the referenced entity. The registry contract is
//! intentionally independent of either feature so the composition boundary
//! can connect Product lifecycle events to Inventory now, and to a remote
//! Inventory service if the application is later split into services.

mod inventory_sellable_item_adapter;

use std::error::Error as StdError;

use async_trait::async_trait;
use thiserror::Error;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub use inventory_sellable_item_adapter::InventorySellableItemAdapter;

/// Opaque reference to a Product-owned sellable identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SellableItemReference(Uuid);

impl SellableItemReference {
    pub const fn from_uuid(value: Uuid) -> Self {
        Self(value)
    }

    pub const fn value(self) -> Uuid {
        self.0
    }
}

impl From<Uuid> for SellableItemReference {
    fn from(value: Uuid) -> Self {
        Self::from_uuid(value)
    }
}

/// Lifecycle event emitted by Product and consumed by Inventory.
///
/// Revisions are monotonic per immutable reference: revision 1 registers
/// the identity and revision 2 retires it. Delivery is at-least-once.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SellableItemLifecycleEvent {
    pub event_id: Uuid,
    pub reference: SellableItemReference,
    pub revision: u8,
    pub transition: SellableItemTransition,
    pub schema_version: u16,
    pub occurred_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SellableItemTransition {
    Registered,
    Retired,
}

/// Failure returned by the Inventory-facing sellable-item contract.
#[derive(Debug, Error)]
pub enum SellableItemRegistryError {
    #[error("Sellable item cannot be unregistered while Inventory stock exists")]
    HasStock,
    #[error("Inventory sellable-item registry is unavailable")]
    Unavailable(#[source] Box<dyn StdError + Send + Sync>),
}

/// Integration contract for ensuring that an externally-owned sellable
/// identity is registered with Inventory.
///
/// Both operations are idempotent. Repeating registration must not create a
/// second Inventory item; repeating unregistration when no item exists is a
/// successful no-op. Inventory refuses unregistration while stock-level rows
/// still reference the item.
#[async_trait]
pub trait SellableItemRegistry: Send + Sync {
    async fn register(
        &self,
        reference: SellableItemReference,
    ) -> Result<(), SellableItemRegistryError>;

    async fn unregister(
        &self,
        reference: SellableItemReference,
    ) -> Result<(), SellableItemRegistryError>;

    async fn apply_lifecycle_event(
        &self,
        event: SellableItemLifecycleEvent,
    ) -> Result<(), SellableItemRegistryError>;
}

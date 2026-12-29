use std::collections::HashSet;

use chrono::{DateTime, Utc};
use thiserror::Error;

use crate::shared::kernel::{AttributeId, AttributeOptionId};

use super::value_objects::{
    InventoryPolicy, Money, MoneyError, ProductId, SellableItemId, SellableItemStatus, Sku,
    SkuError,
};

/// One selected attribute option of a sellable item's combination.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SellableItemOption {
    pub attribute_id: AttributeId,
    pub option_id: AttributeOptionId,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum SellableItemError {
    #[error(transparent)]
    Money(#[from] MoneyError),

    #[error(transparent)]
    Sku(#[from] SkuError),

    #[error("combination has a duplicate attribute")]
    DuplicateAttributeInCombination,

    #[error("combination is immutable unless the item is a draft")]
    CombinationImmutable,

    #[error("invalid status transition from {from:?} to {to:?}")]
    InvalidStatusTransition {
        from: SellableItemStatus,
        to: SellableItemStatus,
    },

    #[error("synchronization sequence is invalid")]
    InvalidSyncSequence,

    #[error("operation timestamp is before the last update")]
    InvalidOperationTimestamp,

    #[error("stored timestamps are invalid")]
    InvalidStoredTimestamps,
}

/// The actual purchasable catalog unit owned by a product.
///
/// The combination is a set of selected attribute options (at most
/// one per attribute), stored in canonical order; the option pairs
/// are the source of truth and the combination key is derived.
/// Draft combinations may be incomplete and editable; once the
/// item leaves draft its combination is immutable — changing it
/// requires a new sellable item. Stock, warehouses, reservations
/// and the *effective* inventory policy do not exist here: they
/// belong to the Inventory feature.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SellableItem {
    id: SellableItemId,
    product_id: ProductId,
    sku: Option<Sku>,
    price: Money,
    combination: Vec<SellableItemOption>,
    status: SellableItemStatus,
    desired_inventory_policy: InventoryPolicy,
    sync_seq: u64,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl SellableItem {
    /// Creates a new draft sellable item. The desired inventory
    /// policy is explicit — there is no implicit default. The
    /// synchronization sequence starts at zero (never activated).
    pub fn create(
        id: SellableItemId,
        product_id: ProductId,
        sku: Option<String>,
        price: Money,
        combination: Vec<SellableItemOption>,
        desired_inventory_policy: InventoryPolicy,
        now: DateTime<Utc>,
    ) -> Result<Self, SellableItemError> {
        Ok(Self {
            id,
            product_id,
            sku: Sku::normalize(sku)?,
            price,
            combination: Self::normalize_combination(combination)?,
            status: SellableItemStatus::Draft,
            desired_inventory_policy,
            sync_seq: 0,
            created_at: now,
            updated_at: now,
        })
    }

    /// Reconstitutes a sellable item from persisted data. All
    /// structural invariants are re-validated, so corrupted stored
    /// data can never produce an item that violates them.
    #[allow(clippy::too_many_arguments)]
    pub fn reconstitute(
        id: SellableItemId,
        product_id: ProductId,
        sku: Option<String>,
        price: Money,
        combination: Vec<SellableItemOption>,
        status: SellableItemStatus,
        desired_inventory_policy: InventoryPolicy,
        sync_seq: u64,
        created_at: DateTime<Utc>,
        updated_at: DateTime<Utc>,
    ) -> Result<Self, SellableItemError> {
        if created_at > updated_at {
            return Err(SellableItemError::InvalidStoredTimestamps);
        }

        // Status/sequence invariant: a draft has never been
        // activated (sequence 0), an active item has been
        // (sequence >= 1). Archived may be either: 0 when archived
        // before activation, >= 1 once ever activated.
        if status.is_draft() && sync_seq != 0 {
            return Err(SellableItemError::InvalidSyncSequence);
        }
        if status.is_active() && sync_seq == 0 {
            return Err(SellableItemError::InvalidSyncSequence);
        }

        Ok(Self {
            id,
            product_id,
            sku: Sku::normalize(sku)?,
            price,
            combination: Self::normalize_combination(combination)?,
            status,
            desired_inventory_policy,
            sync_seq,
            created_at,
            updated_at,
        })
    }

    pub fn id(&self) -> SellableItemId {
        self.id
    }

    pub fn product_id(&self) -> ProductId {
        self.product_id
    }

    pub fn sku(&self) -> Option<&Sku> {
        self.sku.as_ref()
    }

    pub fn price(&self) -> &Money {
        &self.price
    }

    pub fn combination(&self) -> &[SellableItemOption] {
        &self.combination
    }

    /// The canonical identity of this item's combination:
    /// `attribute:option` pairs sorted by attribute id, joined
    /// with `;`. An empty combination produces an empty string.
    /// Derived from the option pairs on every call — never stored
    /// mutably, never independently settable.
    pub fn combination_key(&self) -> String {
        Self::canonical_key(&self.combination)
    }

    pub fn status(&self) -> SellableItemStatus {
        self.status
    }

    pub fn desired_inventory_policy(&self) -> InventoryPolicy {
        self.desired_inventory_policy
    }

    pub fn sync_seq(&self) -> u64 {
        self.sync_seq
    }

    pub fn created_at(&self) -> DateTime<Utc> {
        self.created_at
    }

    pub fn updated_at(&self) -> DateTime<Utc> {
        self.updated_at
    }

    /// Sets the price. The money value is already validated
    /// (non-negative amount, explicit currency).
    pub fn change_price(
        &mut self,
        price: Money,
        now: DateTime<Utc>,
    ) -> Result<(), SellableItemError> {
        self.ensure_valid_operation_time(now)?;
        self.price = price;
        self.updated_at = now;
        Ok(())
    }

    /// Sets the SKU with the established normalization: trimmed,
    /// blank becomes `None`, original casing preserved.
    pub fn change_sku(
        &mut self,
        sku: Option<String>,
        now: DateTime<Utc>,
    ) -> Result<(), SellableItemError> {
        self.ensure_valid_operation_time(now)?;
        self.sku = Sku::normalize(sku)?;
        self.updated_at = now;
        Ok(())
    }

    /// Replaces the combination. Only a draft item's combination
    /// may change; active and archived combinations are immutable.
    /// The replacement may be incomplete (staging) or empty.
    pub fn set_combination(
        &mut self,
        combination: Vec<SellableItemOption>,
        now: DateTime<Utc>,
    ) -> Result<(), SellableItemError> {
        if !self.status.is_draft() {
            return Err(SellableItemError::CombinationImmutable);
        }

        self.ensure_valid_operation_time(now)?;
        self.combination = Self::normalize_combination(combination)?;
        self.updated_at = now;
        Ok(())
    }

    /// Activates a draft item, assigning the next synchronization
    /// sequence (0 → 1 for a first activation). The persistence
    /// layer must commit the matching outbox event in the same
    /// transaction as the item row; the domain guarantees the
    /// assignment, the transaction boundary is the repository's
    /// contract (outbox phase). Completeness of the combination
    /// relative to the product's bound axis configuration is an
    /// application-layer concern (Phase B), not validated here.
    pub fn activate(&mut self, now: DateTime<Utc>) -> Result<(), SellableItemError> {
        if !self.status.is_draft() {
            return Err(SellableItemError::InvalidStatusTransition {
                from: self.status,
                to: SellableItemStatus::Active,
            });
        }

        self.ensure_valid_operation_time(now)?;
        let next_sync_seq = self.next_sync_seq()?;
        self.status = SellableItemStatus::Active;
        self.sync_seq = next_sync_seq;
        self.updated_at = now;
        Ok(())
    }

    /// Archives a draft or active item. The combination is frozen.
    /// Archiving an active item assigns the next synchronization
    /// sequence (same outbox contract as `activate`); archiving a
    /// never-activated draft assigns none and keeps sequence 0.
    pub fn archive(&mut self, now: DateTime<Utc>) -> Result<(), SellableItemError> {
        if self.status.is_archived() {
            return Err(SellableItemError::InvalidStatusTransition {
                from: self.status,
                to: SellableItemStatus::Archived,
            });
        }

        self.ensure_valid_operation_time(now)?;
        let next_sync_seq = if self.status.is_active() {
            Some(self.next_sync_seq()?)
        } else {
            None
        };
        self.status = SellableItemStatus::Archived;
        if let Some(next_sync_seq) = next_sync_seq {
            self.sync_seq = next_sync_seq;
        }
        self.updated_at = now;
        Ok(())
    }

    /// Restores an archived item to active with its original,
    /// unchanged combination, assigning the next synchronization
    /// sequence (same outbox contract as `activate`: the future
    /// repository must persist this change and its matching
    /// outbox event in one transaction). Whether restoration
    /// currently succeeds (options still active, combination
    /// unoccupied) is validated by later phases, not here.
    pub fn restore(&mut self, now: DateTime<Utc>) -> Result<(), SellableItemError> {
        if !self.status.is_archived() {
            return Err(SellableItemError::InvalidStatusTransition {
                from: self.status,
                to: SellableItemStatus::Active,
            });
        }

        self.ensure_valid_operation_time(now)?;
        let next_sync_seq = self.next_sync_seq()?;
        self.status = SellableItemStatus::Active;
        self.sync_seq = next_sync_seq;
        self.updated_at = now;
        Ok(())
    }

    fn next_sync_seq(&self) -> Result<u64, SellableItemError> {
        self.sync_seq
            .checked_add(1)
            .ok_or(SellableItemError::InvalidSyncSequence)
    }

    fn ensure_valid_operation_time(&self, now: DateTime<Utc>) -> Result<(), SellableItemError> {
        if now < self.updated_at {
            return Err(SellableItemError::InvalidOperationTimestamp);
        }
        Ok(())
    }

    /// Sorts a combination canonically (by attribute id) and
    /// rejects duplicate attributes. An empty combination is
    /// valid here: it is the axisless combination, and a draft
    /// may hold a partial combination while being staged.
    fn normalize_combination(
        combination: Vec<SellableItemOption>,
    ) -> Result<Vec<SellableItemOption>, SellableItemError> {
        let mut seen = HashSet::new();
        for option in &combination {
            if !seen.insert(option.attribute_id) {
                return Err(SellableItemError::DuplicateAttributeInCombination);
            }
        }

        let mut sorted = combination;
        sorted.sort_by_key(|option| option.attribute_id.value());
        Ok(sorted)
    }

    fn canonical_key(options: &[SellableItemOption]) -> String {
        let mut sorted: Vec<SellableItemOption> = options.to_vec();
        sorted.sort_by_key(|option| option.attribute_id.value());

        sorted
            .iter()
            .map(|option| {
                format!(
                    "{}:{}",
                    option.attribute_id.value(),
                    option.option_id.value()
                )
            })
            .collect::<Vec<_>>()
            .join(";")
    }
}

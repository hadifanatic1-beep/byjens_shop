use std::sync::Arc;

use async_trait::async_trait;
use chrono::Utc;

use crate::features::inventory::{
    application::ports::{InventoryRepository, InventoryRepositoryError},
    domain::{InventoryItem, InventoryItemId},
};

use super::{SellableItemReference, SellableItemRegistry, SellableItemRegistryError};

/// Composition-boundary adapter from the shared sellable-item contract
/// into Inventory's application repository port.
pub struct InventorySellableItemAdapter {
    repository: Arc<dyn InventoryRepository>,
}

impl InventorySellableItemAdapter {
    pub fn new(repository: Arc<dyn InventoryRepository>) -> Self {
        Self { repository }
    }

    fn unavailable(error: InventoryRepositoryError) -> SellableItemRegistryError {
        SellableItemRegistryError::Unavailable(Box::new(error))
    }
}

#[async_trait]
impl SellableItemRegistry for InventorySellableItemAdapter {
    async fn register(
        &self,
        reference: SellableItemReference,
    ) -> Result<(), SellableItemRegistryError> {
        let existing = self
            .repository
            .find_inventory_item_by_sellable_item(reference)
            .await
            .map_err(Self::unavailable)?;

        if existing.is_some() {
            return Ok(());
        }

        let item = InventoryItem::create(InventoryItemId::new(), reference, Utc::now());

        match self.repository.register_inventory_item(item).await {
            Ok(_) | Err(InventoryRepositoryError::SellableItemAlreadyRegistered) => Ok(()),
            Err(error) => Err(Self::unavailable(error)),
        }
    }

    async fn unregister(
        &self,
        reference: SellableItemReference,
    ) -> Result<(), SellableItemRegistryError> {
        match self
            .repository
            .unregister_inventory_item_by_sellable_item(reference)
            .await
        {
            Ok(()) => Ok(()),
            Err(InventoryRepositoryError::InventoryItemHasStock) => {
                Err(SellableItemRegistryError::HasStock)
            }
            Err(error) => Err(Self::unavailable(error)),
        }
    }
}

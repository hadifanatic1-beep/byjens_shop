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

    async fn apply_lifecycle_event(
        &self,
        event: super::SellableItemLifecycleEvent,
    ) -> Result<(), SellableItemRegistryError> {
        self.repository
            .apply_lifecycle_event(event)
            .await
            .map_err(Self::unavailable)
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

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use chrono::Utc;
    use uuid::Uuid;

    use crate::features::inventory::{
        application::ports::{InventoryRepositoryError, MockInventoryRepository},
        domain::{InventoryItem, InventoryItemId},
    };

    use super::*;

    fn reference() -> SellableItemReference {
        SellableItemReference::from_uuid(Uuid::new_v4())
    }

    fn item(reference: SellableItemReference) -> InventoryItem {
        InventoryItem::create(InventoryItemId::new(), reference, Utc::now())
    }

    #[tokio::test]
    async fn register_is_idempotent_when_item_already_exists() {
        let reference = reference();
        let existing = item(reference);
        let mut repository = MockInventoryRepository::new();

        repository
            .expect_find_inventory_item_by_sellable_item()
            .times(1)
            .returning(move |_| Ok(Some(existing.clone())));
        repository.expect_register_inventory_item().times(0);

        let adapter = InventorySellableItemAdapter::new(Arc::new(repository));

        adapter
            .register(reference)
            .await
            .expect("already registered");
    }

    #[tokio::test]
    async fn register_creates_inventory_item_when_missing() {
        let reference = reference();
        let mut repository = MockInventoryRepository::new();

        repository
            .expect_find_inventory_item_by_sellable_item()
            .times(1)
            .returning(|_| Ok(None));
        repository
            .expect_register_inventory_item()
            .times(1)
            .returning(Ok);

        let adapter = InventorySellableItemAdapter::new(Arc::new(repository));

        adapter.register(reference).await.expect("registered");
    }

    #[tokio::test]
    async fn register_treats_a_concurrent_duplicate_as_success() {
        let reference = reference();
        let mut repository = MockInventoryRepository::new();

        repository
            .expect_find_inventory_item_by_sellable_item()
            .times(1)
            .returning(|_| Ok(None));
        repository
            .expect_register_inventory_item()
            .times(1)
            .returning(|_| Err(InventoryRepositoryError::SellableItemAlreadyRegistered));

        let adapter = InventorySellableItemAdapter::new(Arc::new(repository));

        adapter
            .register(reference)
            .await
            .expect("concurrent registration is idempotent");
    }

    #[tokio::test]
    async fn unregister_rejects_items_that_still_have_stock() {
        let reference = reference();
        let mut repository = MockInventoryRepository::new();

        repository
            .expect_unregister_inventory_item_by_sellable_item()
            .times(1)
            .returning(|_| Err(InventoryRepositoryError::InventoryItemHasStock));

        let adapter = InventorySellableItemAdapter::new(Arc::new(repository));

        let result = adapter.unregister(reference).await;

        assert!(matches!(result, Err(SellableItemRegistryError::HasStock)));
    }

    #[tokio::test]
    async fn unregister_is_idempotent_when_registration_is_missing() {
        let reference = reference();
        let mut repository = MockInventoryRepository::new();

        repository
            .expect_unregister_inventory_item_by_sellable_item()
            .times(1)
            .returning(|_| Ok(()));

        let adapter = InventorySellableItemAdapter::new(Arc::new(repository));

        adapter
            .unregister(reference)
            .await
            .expect("missing is a no-op");
    }
}

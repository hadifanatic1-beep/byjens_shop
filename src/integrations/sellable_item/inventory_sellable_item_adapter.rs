use std::sync::Arc;

use async_trait::async_trait;
use chrono::Utc;
use uuid::Uuid;

use crate::features::inventory::application::ports::{
    InventoryRepository, InventoryRepositoryError,
};

use super::{
    SellableItemLifecycleEvent, SellableItemReference, SellableItemRegistry,
    SellableItemRegistryError,
};

/// Composition-boundary adapter from the shared lifecycle contract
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
        self.apply_lifecycle_event(SellableItemLifecycleEvent {
            event_id: Uuid::new_v4(),
            reference,
            revision: 1,
            transition: super::SellableItemTransition::Registered,
            schema_version: 1,
            occurred_at: Utc::now(),
        })
        .await
    }

    async fn unregister(
        &self,
        reference: SellableItemReference,
    ) -> Result<(), SellableItemRegistryError> {
        self.apply_lifecycle_event(SellableItemLifecycleEvent {
            event_id: Uuid::new_v4(),
            reference,
            revision: 2,
            transition: super::SellableItemTransition::Retired,
            schema_version: 1,
            occurred_at: Utc::now(),
        })
        .await
    }

    async fn apply_lifecycle_event(
        &self,
        event: SellableItemLifecycleEvent,
    ) -> Result<(), SellableItemRegistryError> {
        self.repository
            .apply_lifecycle_event(event)
            .await
            .map_err(Self::unavailable)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use uuid::Uuid;

    use crate::features::inventory::application::ports::MockInventoryRepository;

    use super::*;

    fn reference() -> SellableItemReference {
        SellableItemReference::from_uuid(Uuid::new_v4())
    }

    #[tokio::test]
    async fn register_dispatches_revision_one_registered_event() {
        let mut repository = MockInventoryRepository::new();
        repository
            .expect_apply_lifecycle_event()
            .times(1)
            .withf(|event| {
                event.revision == 1
                    && event.transition == super::super::SellableItemTransition::Registered
            })
            .returning(|_| Ok(()));

        let adapter = InventorySellableItemAdapter::new(Arc::new(repository));
        adapter.register(reference()).await.expect("registered");
    }

    #[tokio::test]
    async fn unregister_dispatches_revision_two_retired_event() {
        let mut repository = MockInventoryRepository::new();
        repository
            .expect_apply_lifecycle_event()
            .times(1)
            .withf(|event| {
                event.revision == 2
                    && event.transition == super::super::SellableItemTransition::Retired
            })
            .returning(|_| Ok(()));

        let adapter = InventorySellableItemAdapter::new(Arc::new(repository));
        adapter.unregister(reference()).await.expect("retired");
    }
}

use std::sync::Arc;

use crate::{
    features::inventory::application::ports::{
        StockLedgerReconciliationPage, StockLedgerReconciliationRepository,
        StockLedgerReconciliationRepositoryError,
    },
    shared::pagination::Pagination,
};

#[derive(Debug, thiserror::Error)]
pub enum ReconcileStockLedgerError {
    #[error(transparent)]
    Repository(#[from] StockLedgerReconciliationRepositoryError),
}

pub struct ReconcileStockLedger {
    repository: Arc<dyn StockLedgerReconciliationRepository>,
}

impl ReconcileStockLedger {
    pub fn new(repository: Arc<dyn StockLedgerReconciliationRepository>) -> Self {
        Self { repository }
    }

    pub async fn execute(
        &self,
        pagination: Pagination,
    ) -> Result<StockLedgerReconciliationPage, ReconcileStockLedgerError> {
        Ok(self.repository.reconcile(pagination).await?)
    }
}

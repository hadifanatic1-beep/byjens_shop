use async_trait::async_trait;
use thiserror::Error;

use crate::shared::pagination::{PaginatedResult, Pagination};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StockLedgerReconciliationIssueCode {
    MovementSequenceGap,
    MovementBalanceChainMismatch,
    ProjectionSequenceMismatch,
    ProjectionQuantityMismatch,
    MovementWithoutStockLevel,
}

impl StockLedgerReconciliationIssueCode {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "movement_sequence_gap" => Some(Self::MovementSequenceGap),
            "movement_balance_chain_mismatch" => Some(Self::MovementBalanceChainMismatch),
            "projection_sequence_mismatch" => Some(Self::ProjectionSequenceMismatch),
            "projection_quantity_mismatch" => Some(Self::ProjectionQuantityMismatch),
            "movement_without_stock_level" => Some(Self::MovementWithoutStockLevel),
            _ => None,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::MovementSequenceGap => "movement_sequence_gap",
            Self::MovementBalanceChainMismatch => "movement_balance_chain_mismatch",
            Self::ProjectionSequenceMismatch => "projection_sequence_mismatch",
            Self::ProjectionQuantityMismatch => "projection_quantity_mismatch",
            Self::MovementWithoutStockLevel => "movement_without_stock_level",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StockLedgerReconciliationIssue {
    pub inventory_item_id: uuid::Uuid,
    pub warehouse_id: uuid::Uuid,
    pub code: StockLedgerReconciliationIssueCode,
    pub movement_sequence: Option<i64>,
    pub projection_sequence: Option<i64>,
    pub ledger_sequence: Option<i64>,
    pub projection_on_hand: Option<i64>,
    pub ledger_on_hand: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StockLedgerReconciliationPage {
    pub issues: PaginatedResult<StockLedgerReconciliationIssue>,
    pub stock_levels_checked: u64,
    pub movements_checked: u64,
}

#[derive(Debug, Error)]
pub enum StockLedgerReconciliationRepositoryError {
    #[error("Stored Inventory reconciliation data is invalid: {0}")]
    InvalidStoredData(String),
    #[error("Inventory reconciliation storage error: {0}")]
    Storage(#[source] Box<dyn std::error::Error + Send + Sync>),
}

#[cfg_attr(test, mockall::automock)]
#[async_trait]
pub trait StockLedgerReconciliationRepository: Send + Sync {
    async fn reconcile(
        &self,
        pagination: Pagination,
    ) -> Result<StockLedgerReconciliationPage, StockLedgerReconciliationRepositoryError>;
}

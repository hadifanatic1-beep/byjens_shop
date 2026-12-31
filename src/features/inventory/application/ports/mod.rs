mod inventory_repository;
mod stock_ledger_reconciliation_repository;
mod stock_movement_read_repository;
mod stock_movement_repository;
mod stock_reservation_read_repository;
mod stock_reservation_repository;

pub use inventory_repository::{InventoryRepository, InventoryRepositoryError};
pub use stock_ledger_reconciliation_repository::{
    StockLedgerReconciliationIssue, StockLedgerReconciliationIssueCode,
    StockLedgerReconciliationPage, StockLedgerReconciliationRepository,
    StockLedgerReconciliationRepositoryError,
};
pub use stock_movement_read_repository::{
    StockMovementHistoryFilter, StockMovementReadRepository, StockMovementReadRepositoryError,
};
pub use stock_movement_repository::{
    MovementOperation, StockMovementDraft, StockMovementRepository, StockMovementRepositoryError,
    StockMovementResult,
};
pub use stock_reservation_read_repository::{
    StockReservationEvent, StockReservationHistoryFilter, StockReservationReadRepository,
    StockReservationReadRepositoryError,
};
pub use stock_reservation_repository::{
    ChangeStockReservation, CreateStockReservation, StockReservationCommandResult,
    StockReservationRepository, StockReservationRepositoryError,
};

#[cfg(test)]
pub use inventory_repository::MockInventoryRepository;
#[cfg(test)]
pub use stock_ledger_reconciliation_repository::MockStockLedgerReconciliationRepository;
#[cfg(test)]
pub use stock_movement_read_repository::MockStockMovementReadRepository;
#[cfg(test)]
pub use stock_movement_repository::MockStockMovementRepository;
#[cfg(test)]
pub use stock_reservation_read_repository::MockStockReservationReadRepository;
#[cfg(test)]
pub use stock_reservation_repository::MockStockReservationRepository;

# Phase E6-E — Stock Ledger Hardening and Reconciliation

Status: implementation delivered as a reviewable PR; this document describes the diagnostic behavior.

## Purpose

The movement ledger is the immutable record of each on-hand change. The stock-level row is its operational projection. E6-E adds a read-only reconciliation path that detects divergence without repairing or mutating either side.

## Checks

The reconciliation query reports:

- `movement_sequence_gap`: a movement sequence is not the previous sequence plus one, starting at one.
- `movement_balance_chain_mismatch`: a movement's `quantity_before` does not equal the previous movement's `quantity_after` (or zero for the first movement).
- `projection_sequence_mismatch`: `last_movement_sequence` differs from the latest ledger sequence, using zero when no movement exists.
- `projection_quantity_mismatch`: `on_hand_quantity` differs from the latest ledger `quantity_after`, using zero when no movement exists.
- `movement_without_stock_level`: a ledger row has no corresponding stock-level projection.

Each issue includes the item and warehouse IDs, relevant sequence values, and the projection/ledger quantities where applicable. Results are ordered deterministically and paginated. Counts and rows for each page are read from one PostgreSQL REPEATABLE READ, READ ONLY transaction.

## Run

Set `DATABASE_URL` to the intended PostgreSQL database, then run:

```sh
cargo run --bin reconcile_inventory_stock_ledger
```

The command scans issue pages of 100 rows, prints a summary, and exits with status 0 when clean or status 1 when discrepancies are found. Database/query failures return a non-zero process error. It never writes to Inventory tables.

The command requires the same database privileges as the application read path. Do not point it at a production database without following the normal operational approval process.

## Operational guarantees and limits

- The reconciliation path uses only SELECT statements and a read-only transaction.
- It does not lock stock-level or movement rows for update, disable constraints, or repair balances.
- It does not expose diagnostics through a public HTTP route.
- It checks the complete ledger/projection state visible to each page's consistent snapshot. Because pages are separate read-only transactions, concurrent writes between pages can be observed by later pages; run during a quiet window when a whole-run point-in-time snapshot is required.
- PostgreSQL's deferred consistency constraints remain the primary commit-time protection. Reconciliation is a diagnostic backstop for operational drift, disabled constraints, manual intervention, or historical corruption.

## Response procedure

Treat every issue as an investigation signal. Preserve movement history. Do not update `on_hand_quantity`, `last_movement_sequence`, or ledger rows as an automated response. Determine the cause and prepare a separately reviewed, auditable recovery procedure before any corrective action.

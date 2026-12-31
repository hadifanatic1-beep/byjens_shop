# Phase E7 — Stock Reservations

Status: **E7-A through E7-D implemented**

## Ownership and model

Inventory owns reservation state. A reservation identifies exactly one `(inventory_item_id, warehouse_id)` pair and stores an opaque external reference as `reference_type` + `reference_id`. There is no foreign key or Rust dependency on Order, Product, or another feature.

For one stock-level row:

`available_quantity = on_hand_quantity - reserved_quantity`

- `on_hand_quantity` changes only through actual stock movements.
- `reserved_quantity` is updated atomically with reservation header and event writes.
- Reserving and releasing stock never insert a movement row.
- Fulfillment atomically decreases on-hand and reserved quantities and inserts one immutable Issue movement.

## E7-C — Atomic reserve and release

`ReserveStock` validates positive quantity, optional future expiry, active InventoryItem and warehouse, and an existing stock-level row. It locks InventoryItem, Warehouse, then StockLevel and verifies available quantity before incrementing reserved quantity.

The reservation header and initial `reserved` event are inserted in the same transaction as the projection update. The creation idempotency key is stored on the header and initial event. Reusing a key with a different normalized command is a conflict; an identical command replays the existing reservation.

`ReleaseStock` supports partial or full release. It uses the same stock-scope-first lock order, updates the aggregate accounting, decrements reserved quantity, and appends one event atomically. Release remains allowed for reservations whose item has since been retired or whose warehouse has become inactive, so stock cannot become permanently stranded by lifecycle changes.

## E7-D — Atomic fulfillment and movement ledger

`FulfillStockReservation` supports partial or full fulfillment. It locks InventoryItem, Warehouse, StockLevel, then Reservation. It checks active lifecycle state and the reservation expiry deadline. In one PostgreSQL transaction it:
1. updates fulfilled accounting and reservation status;
2. decreases `on_hand_quantity` and `reserved_quantity`;
3. advances `last_movement_sequence`;
4. appends one immutable Issue movement with source `stock_reservation` and the reservation UUID;
5. appends one immutable reservation event.

The deferred movement-ledger consistency constraint validates the stock projection and ledger at commit. A failure rolls back all five writes. Direct Issue and negative Adjustment operations already lock the same StockLevel row and cannot reduce on-hand below reserved quantity, so they serialize safely with reserve/release/fulfill.

## Idempotency and concurrency

Creation keys are unique in reservation headers; command keys are unique in immutable reservation events. The repository checks an existing key before mutation and rechecks after taking the stock-scope locks. A unique-constraint race is resolved after rollback by loading and comparing the winning command. Reusing a key for another reservation, operation, or quantity is rejected.

The lock order for stock-changing operations is InventoryItem `FOR SHARE`, Warehouse `FOR SHARE`, StockLevel `FOR UPDATE`, then Reservation `FOR UPDATE`. When a reservation ID is supplied, its immutable stock scope is read first without a lock; the rows are then locked in the global order and the reservation scope is verified again.

## Scope

No HTTP routes or Order coupling are introduced. Application use cases and PostgreSQL persistence are wired as feature-level capabilities for later presentation integration. Automatic expiry processing and reservation history/read APIs remain follow-up work.

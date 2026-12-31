# Phase E7 — Stock Reservations

Status: **E7-A through E7-F implemented**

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

## E7-E — Reservation queries and immutable history

Inventory exposes read-only reservation queries without depending on Order or Product:
- `GET /inventory/reservations` supports item, warehouse, external reference, status, expiry-window and pagination filters.
- `GET /inventory/reservations/{reservation_id}` retrieves one reservation.
- `GET /inventory/reservations/references/{reference_type}/{reference_id}` retrieves reservations associated with an opaque external reference.
- `GET /inventory/reservations/{reservation_id}/events` returns immutable events in ascending sequence order, with pagination.

The read repository maps persisted rows back through the reservation aggregate's reconstitution invariants. Event history is read-only; the database trigger continues to reject event updates, deletes and truncation.

## E7-F — Bounded expiry processing

`ExpireDueStockReservations` processes at most 500 due active reservations per invocation (default HTTP batch size: 100). Each reservation is expired in its own transaction:
1. Candidate IDs are selected without row locks.
2. The transaction locks InventoryItem, Warehouse, StockLevel and Reservation in the global order.
3. The aggregate is rechecked under lock; terminal or not-yet-due reservations become no-ops.
4. The remaining reserved quantity is subtracted from the stock-level projection, reservation accounting is advanced, and one immutable `expired` event is appended atomically.

The operation remains valid after item retirement or warehouse deactivation so that reserved stock cannot be stranded. Concurrent workers may select the same candidate; row locking and the status recheck ensure only one worker applies the transition. Repeated invocations are idempotent.

`POST /inventory/reservations/expire-due?limit=100` is an authenticated maintenance endpoint intended to be called by an external scheduler/worker. No in-process scheduler is started by the application.

## Scope

Inventory remains independent of Order and Product. The external reference is opaque and is never resolved through another feature. Reservation/release/expiry are not stock movements; only fulfillment writes an Issue movement to the stock ledger.

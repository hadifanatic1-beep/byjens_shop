# Phase E7 — Stock Reservations

Status: **E7-A architecture and E7-B aggregate/schema baseline**

## 1. Ownership and boundary

Inventory owns reservations and their quantity accounting. A reservation identifies exactly one `(inventory_item_id, warehouse_id)` pair and stores an opaque external reference as `reference_type` + `reference_id`. There is no foreign key or Rust dependency on Order, Product, or another feature.

E7-A/E7-B do not add HTTP routes, call external services, change Product stock fields, or perform reservation commands in a repository. The next phases add those behaviors behind Inventory-owned application ports.

## 2. Meaning of quantities

For one stock-level row:

`available_quantity = on_hand_quantity - reserved_quantity`

- `on_hand_quantity` is physically held stock and is changed only by stock movements.
- `reserved_quantity` is the amount committed to active reservations and is a projection updated atomically by E7-C.
- Reserving or releasing stock never inserts an `inventory_stock_movements` row.
- Fulfillment is the point at which reserved units become an actual outbound movement. E7-D must atomically decrement on-hand and reserved quantities and append the corresponding Issue movement in the same transaction.

The existing `inventory_stock_levels.reserved_quantity` column and its `0 <= reserved_quantity <= on_hand_quantity` constraint are reused; E7-B does not duplicate this counter in a second projection.

A reservation must reference an existing stock-level row. A missing stock-level row means zero stock and cannot be reserved. E7-C must read/lock the row and fail with insufficient stock; it must not create a zero-balance row as a side effect of a failed reservation.

## 3. Aggregate scope and lifecycle

The first implementation intentionally supports one item at one warehouse per reservation. Multi-line reservations require a parent aggregate plus allocations and a deterministic multi-row lock protocol; they are not silently represented as one reservation.

The aggregate stores total quantity and three cumulative outcome counters:

- `fulfilled_quantity`
- `released_quantity`
- `expired_quantity`

The invariant is:

`0 <= fulfilled + released + expired <= quantity`

`remaining_quantity = quantity - fulfilled - released - expired`

The status is derived from these values:

| Status | Meaning |
|---|---|
| `active` | Some quantity remains unresolved |
| `fulfilled` | All quantity was fulfilled |
| `released` | All quantity was released without fulfillment |
| `expired` | At least some quantity expired and no quantity remains |
| `closed` | No quantity remains and fulfillment plus release produced a mixed outcome |

Partial fulfillment/release is represented by the counters while status remains `active`; it does not need combinatorial statuses such as `partially_fulfilled_and_partially_released`.

An optional `expires_at` supports reservations that do not expire as well as time-bounded reservations. No background scheduler is introduced in E7-A/E7-B. An expiry worker/use case in a later step must lock the reservation and stock-level row, expire only the remaining quantity, and be idempotent. Fulfill/release commands must reject an already-expired deadline even if the expiry event has not yet been processed.

## 4. Idempotency

Reservation creation has a caller-supplied UUID `idempotency_key`, unique across reservation headers. The same key with the same normalized request must replay the original reservation; the same key with a different item, warehouse, external reference, quantity, or expiry must return an idempotency conflict.

Each subsequent state-changing command has its own idempotency key, stored on its immutable event row. Repeating the same command key must replay its event; reusing it with a different command payload must return a conflict. Unique constraints are the final concurrent-request guard; E7-C must roll back a losing transaction before reading and comparing the winner.

## 5. Persistence model

### `inventory_stock_reservations`

One mutable aggregate row per reservation, with external reference, creation idempotency key, total quantity, fulfilled/released/expired counters, derived terminal status, optional expiry, and timestamps. Its composite FK to `inventory_stock_levels` enforces that the referenced stock scope exists and cannot be deleted while reservation history exists.

Indexes support stock-scope history, external-reference lookup, and active expiry scans. No speculative uniqueness constraint is placed on external references: one order may legitimately create separate reservations (for example, separate fulfillment attempts or warehouses).

### `inventory_stock_reservation_events`

Append-only event history with a per-reservation sequence, event type, positive affected quantity, remaining quantity after the event, idempotency key, and occurrence time. UPDATE, DELETE, and TRUNCATE are rejected by database triggers. Event sequence and idempotency uniqueness are enforced by PostgreSQL.

E7-C must insert the initial `reserved` event in the same transaction as the header and stock-level reserved counter. Each fulfill/release/expire transition must update the header and stock projection and append exactly one event atomically. No operation may rewrite old event rows.

## 6. Concurrency contract for E7-C/E7-D

All reservation commands for a stock scope must serialize on the existing `inventory_stock_levels` row with `FOR UPDATE`. A missing row is an insufficient-stock result; do not insert one. The lock protects the available quantity check and the `reserved_quantity` update.

To prevent races with direct Issue/negative Adjustment commands, E6 movement commands already reject a resulting on-hand quantity below `reserved_quantity`. This invariant must remain true. Fulfillment must use the same stock-level row lock and the same transaction as its Issue movement; it must not call the public Issue use case in a nested transaction.

For operations involving both a reservation and a stock-level row, use one documented global lock order. E7-C should lock the stock-level row first, then the reservation row; expiry and release must follow the same order. If a future command starts from a reservation ID, it must resolve the immutable stock scope, lock the stock-level row, then re-read/lock the reservation and verify the scope is unchanged.

E7-C should use conditional SQL as a final guard, e.g. `reserved_quantity + requested_quantity <= on_hand_quantity`, even after locking. All quantities remain integer `BIGINT` / Rust `i64`; floating-point quantities are not allowed.

## 7. Required E7-C/E7-D behavior

- Create reservation: validate active InventoryItem and warehouse, existing stock row, positive quantity, sufficient available stock, idempotency, then increment reserved and append header + `reserved` event atomically.
- Partial/full release: decrement reserved by released quantity, increment released counter, append event atomically. It does not change on-hand or the movement ledger.
- Partial/full fulfillment: decrement both on-hand and reserved by fulfilled quantity, increment fulfilled counter, append the actual Issue movement and reservation event in the same transaction.
- Expiry: decrement reserved by the remaining quantity, increment expired counter, append an `expired` event atomically.
- A terminal reservation cannot be fulfilled/released/expired again.
- A failed operation leaves header, event history, reserved counter, on-hand, and movement ledger unchanged.

## 8. Scope of this delivery

E7-A/E7-B introduce the design baseline, domain aggregate, SQL migration, and Diesel schema declarations only. They intentionally do not add application commands, persistence repositories, HTTP routes, automatic expiry jobs, or fulfillment behavior. Those belong to E7-C through E7-F and must be covered by PostgreSQL concurrency/idempotency tests.

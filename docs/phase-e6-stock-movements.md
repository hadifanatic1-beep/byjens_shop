# Phase E6 — Stock Movements

Status: **DESIGN BASELINE — E6-A. No runtime or database changes are included in this document.**

## 1. Purpose and scope

E6 introduces an auditable ledger for every change to on-hand stock. It turns Inventory stock changes into explicit, validated operations rather than direct edits to `inventory_stock_levels.on_hand_quantity`.

The core distinction is:

- `inventory_stock_movements` is the immutable history of why and how on-hand stock changed.
- `inventory_stock_levels` is the current, warehouse-scoped projection used for operational reads.

Both are updated in one Inventory-owned PostgreSQL transaction. A committed movement and its resulting stock level must never disagree.

E6 does not migrate Product's existing `stock_quantity` fields, dual-write Product and Inventory, or declare Inventory the live source of truth for Product-facing stock. That ownership cutover requires a separately designed migration and integration phase.

## 2. Accepted domain decisions

### 2.1 Movement types

The initial command surface has three business operations:

| Movement type | Meaning | On-hand delta |
|---|---|---:|
| `Receipt` | Stock is received into one warehouse | Positive |
| `Issue` | Stock leaves one warehouse | Negative |
| `Adjustment` | A counted/corrected quantity differs from the current quantity | Positive or negative, never zero |

The command accepts a positive quantity for Receipt and Issue; the domain derives the signed delta. Adjustment accepts an explicit non-zero signed delta and requires a reason code. This prevents callers from accidentally expressing a receipt as a negative quantity or an issue as a positive quantity.

An opening balance imported during rollout is represented by a system-only opening-balance adjustment with a dedicated reason code. It is not an ordinary user command.

Transfers are not a movement type in E6. E8 will model a transfer as a distinct business operation that produces linked outbound and inbound ledger entries, rather than pretending that a transfer is an unrelated issue and receipt.

### 2.2 Quantity rules

- All quantities use integer base units (`BIGINT` / Rust `i64`); no floating-point arithmetic.
- A movement delta must be non-zero.
- `on_hand_after = on_hand_before + quantity_delta`.
- `on_hand_after` cannot be negative.
- Reserved quantity is not changed by E6 movements.
- An Issue or negative Adjustment must leave `on_hand_after >= reserved_quantity`; otherwise it would make available stock negative and is rejected.
- E6 does not create, consume, or release reservations. Those operations belong to E7.
- A missing stock-level row continues to mean zero stock. The first movement creates the zero baseline row and then applies the movement.

### 2.3 Lifecycle and warehouse eligibility

- A movement can be recorded only for an InventoryItem whose lifecycle status is `Active`.
- A `Retired` InventoryItem rejects all new movements. Existing movement history and stock levels remain readable and preserved.
- A movement can be recorded only in an `Active` warehouse. An inactive warehouse remains queryable for history but cannot accept new movements.
- Inventory remains independent of Product and Variant domain types. A command identifies stock through `InventoryItemId` and `WarehouseId`; Product integration continues to use the opaque SellableItem contract.

## 3. Domain model

### 3.1 StockMovement

The domain entity/value model should capture at least:

- `id: StockMovementId`
- `inventory_item_id: InventoryItemId`
- `warehouse_id: WarehouseId`
- `sequence: i64` — strictly increasing within one inventory-item/warehouse pair
- `movement_type: Receipt | Issue | Adjustment | OpeningBalance`
- `quantity_delta: i64` — signed, non-zero change to on-hand
- `quantity_before: i64`
- `quantity_after: i64`
- `reason_code: Option<MovementReasonCode>`
- `idempotency_key: UUID`
- optional source correlation: `source_type` and `source_id`, both present or both absent, with no cross-feature foreign key
- `recorded_at: DateTime<Utc>`

The domain validates movement-type/sign combinations, the before/delta/after equation, non-negative balances, and the reason requirements. `OpeningBalance` is reserved for controlled migration/import paths, not exposed as an ordinary public command.

Actor/user identity is deliberately not made mandatory in E6 because the current Inventory command boundary does not yet establish an authenticated actor contract. It can be added when the authorization/audit context is defined; it must not be fabricated by the repository.

### 3.2 StockLevel

Extend the current StockLevel state with:

- `last_movement_sequence: i64`, initially zero
- existing `on_hand_quantity`, `reserved_quantity`, and `updated_at`

The StockLevel remains a projection, not an audit record. The sequence points to the last applied movement for that item and warehouse.

## 4. Persistence model and database invariants

### 4.1 Movement table

The proposed `inventory_stock_movements` table contains:

| Column | Rule / purpose |
|---|---|
| `id UUID PRIMARY KEY` | Movement identity |
| `inventory_item_id UUID NOT NULL` | Inventory-owned item |
| `warehouse_id UUID NOT NULL` | Warehouse receiving the change |
| `sequence BIGINT NOT NULL` | Per-item/per-warehouse sequence |
| `movement_type VARCHAR(24) NOT NULL` | receipt, issue, adjustment, opening_balance |
| `quantity_delta BIGINT NOT NULL` | Signed, non-zero change |
| `quantity_before BIGINT NOT NULL` | On-hand immediately before this movement |
| `quantity_after BIGINT NOT NULL` | On-hand immediately after this movement |
| `reason_code VARCHAR(32) NULL` | Required for Adjustment and OpeningBalance |
| `idempotency_key UUID NOT NULL` | Unique command key |
| `source_type VARCHAR(48) NULL` | Optional external source kind |
| `source_id UUID NULL` | Optional external source identity |
| `recorded_at TIMESTAMPTZ NOT NULL` | Server/database recording time |

Required constraints and indexes:

- Primary key on `id`.
- Unique `(inventory_item_id, warehouse_id, sequence)`.
- Unique `idempotency_key`.
- Foreign key `(inventory_item_id, warehouse_id)` to `inventory_stock_levels` with `ON DELETE RESTRICT`, so a movement cannot outlive or be detached from its stock projection.
- `sequence > 0`, `quantity_delta <> 0`, `quantity_before >= 0`, `quantity_after >= 0`, and `quantity_after = quantity_before + quantity_delta`.
- Receipt requires positive delta; Issue requires negative delta; Adjustment permits either sign but requires a reason; OpeningBalance is reserved and requires its dedicated reason.
- Source correlation columns are either both null or both non-null.
- Index `(inventory_item_id, warehouse_id, sequence DESC)` supports per-stock history.
- Indexes for source correlation may be added when an actual source integration requires them; do not add speculative indexes.

### 4.2 Stock-level sequence

Add `last_movement_sequence BIGINT NOT NULL DEFAULT 0` to `inventory_stock_levels`.

The sequence is incremented while the stock-level row is locked. Each inserted movement receives exactly the new sequence. This provides an unambiguous order even when two concurrent operations have the same timestamp.

If E6 is deployed when any stock-level rows already have non-zero on-hand quantities, the migration must create a corresponding opening-balance movement (sequence 1, before 0, after the existing on-hand quantity) and set the sequence to 1. It must never silently adopt a non-zero balance with no ledger explanation. Zero-balance rows may remain at sequence 0.

### 4.3 Append-only history and projection consistency

Movement rows are append-only:

- Application repositories expose insert and read operations only; no update/delete use cases.
- A database trigger rejects UPDATE and DELETE on movement rows.
- FKs use RESTRICT; stock history cannot be removed by deleting an item or warehouse.

The database must also protect the ledger/projection invariant at transaction commit. Use deferred constraint triggers (or an equally strong PostgreSQL mechanism) on movement and stock-level writes to verify for each pair that:

1. `last_movement_sequence` equals the highest persisted movement sequence (or zero if there are no movements); and
2. when the sequence is zero, on-hand is zero; otherwise the latest movement's `sequence` and `quantity_after` equal the StockLevel sequence and on-hand quantity.

This permits the repository to insert the movement and update the StockLevel in either order inside one transaction, while rejecting a commit that changes only one side. The trigger implementation and its concurrency behavior must be covered by PostgreSQL integration tests in E6-B/E6-C.

## 5. Atomic command transaction

Every Receipt, Issue, or Adjustment is one Inventory-local PostgreSQL transaction. The repository is the only write path for the ledger/projection pair.

The transaction follows this lock order:

1. Lock the InventoryItem row with `FOR SHARE`; validate it is Active. Shared locks allow independent warehouse movements for the same item to proceed concurrently, while conflicting with a lifecycle status update.
2. Lock the Warehouse row with `FOR SHARE` (or an equivalent lock that conflicts with status changes); validate it is Active.
3. Ensure the stock-level row exists using insert-on-conflict-do-nothing, then lock it with `FOR UPDATE`.
4. Re-check the requested command's effect against the locked on-hand and reserved quantities.
5. Compute the next sequence and before/after quantities.
6. Insert the immutable movement row.
7. Update StockLevel on-hand, sequence, and timestamp.
8. Commit. Deferred database constraints verify the ledger/projection invariant.

No network call, Product lookup, or cross-feature operation occurs while these locks are held.

A failed validation, unique constraint, insert, update, or deferred trigger aborts the entire transaction. There must be no path where a movement commits without the balance change, or vice versa.

## 6. Idempotency contract

Every command requires a caller-generated UUID `idempotency_key`. The unique constraint on the movement table is the final concurrency guard.

- Repeating the same key with the same normalized command returns the original movement result and does not apply another delta.
- Reusing the same key with a different item, warehouse, movement type, quantity, reason, or source correlation returns an explicit `IdempotencyConflict`.
- Concurrent duplicate requests may race. A unique-key conflict must roll back the losing transaction before the repository loads and compares the already committed movement.
- A duplicate request must not be interpreted as a second movement merely because it arrives with a new HTTP request or process instance.

The idempotency contract applies to the command effect. It does not guarantee that a retried response contains the exact historical StockLevel snapshot if later movements have since occurred; the response should distinguish the original movement from the current balance read.

## 7. Application boundary

The initial application commands are:

- `ReceiveStock`
- `IssueStock`
- `AdjustStock`

They depend on Inventory-owned application ports and return the persisted StockMovement plus the resulting StockLevel (or a clearly documented idempotent replay result).

The write repository owns the transaction and persistence coordination. Read-side operations should expose:

- current stock level by item and warehouse;
- movement history for one item/warehouse, ordered by sequence;
- optionally item-wide history across warehouses with an explicit deterministic order.

History queries must be paginated and must not load an unbounded ledger into memory. Read models may be introduced without weakening append-only guarantees.

The API must validate positive Receipt/Issue quantities, non-zero Adjustment deltas, reason codes, UUID idempotency keys, and pagination bounds. Domain and database invariants remain authoritative even when API validation exists.

## 8. Concurrency and failure behavior

- Two movements for the same item and warehouse serialize on the StockLevel row and receive distinct consecutive sequence numbers.
- Movements for different item/warehouse pairs can proceed concurrently.
- The InventoryItem lock serializes a movement against lifecycle retirement. If retirement wins first, the movement is rejected; if the movement wins first, it commits before retirement is applied. This is consistent with E5's asynchronous lifecycle delivery boundary.
- Warehouse status changes serialize against movement commands through the warehouse row lock.
- A deadlock/serialization failure is a retryable transaction failure; the caller must reuse the same idempotency key.
- Database connection loss before commit is an unknown outcome; retry with the same key resolves whether the original transaction committed.
- A failed command leaves both the ledger and StockLevel unchanged.

## 9. Testing requirements

PostgreSQL-backed tests are required for the actual transaction and constraint behavior:

1. Receipt creates a movement and increments on-hand.
2. Issue decrements on-hand and cannot make on-hand negative.
3. Issue/negative adjustment cannot reduce on-hand below reserved quantity.
4. Positive and negative adjustments require a reason and preserve the arithmetic invariant.
5. Zero delta and invalid movement-type/sign combinations are rejected.
6. Retired InventoryItems and inactive warehouses reject movements.
7. Duplicate idempotency key + same command has one effect and returns the original movement.
8. Duplicate idempotency key + different command returns IdempotencyConflict.
9. Concurrent same-key requests produce one movement/effect.
10. Concurrent different-key movements for one stock pair get unique consecutive sequences and a correct final balance.
11. Movements for different stock pairs do not share an unnecessary global lock.
12. Direct UPDATE/DELETE of a movement is rejected.
13. A stock-level-only change and a movement-only insert fail the deferred consistency check.
14. Existing non-zero balances are migrated to opening-balance ledger entries.
15. Movement history is ordered by sequence and remains after attempted item/warehouse deletion.

Unit tests cover domain arithmetic and command validation; integration tests use real PostgreSQL for locking, unique constraints, triggers, and rollback behavior.

## 10. Explicit non-goals

E6 does not implement:

- reservations or reserved-quantity changes (E7);
- warehouse transfers (E8);
- purchase orders, supplier receipts, sales order fulfilment, returns, or external accounting integrations;
- Product/Variant stock_quantity migration or dual-write;
- stock availability projections across multiple features;
- physical deletion or retention/purge of Inventory history;
- authenticated actor identity until the application has an explicit actor contract.

These concerns must not be smuggled into the initial movement model as speculative dependencies.

## 11. Proposed implementation sequence

| Step | Scope | Exit criteria |
|---|---|---|
| E6-A | Architecture and domain/persistence decisions (this document) | Decisions reviewed and merged |
| E6-B | Domain model, migration, schema, immutable ledger constraints | Domain tests and migration/constraint tests pass |
| E6-C | Atomic movement repository and Receive/Issue/Adjust use cases | PostgreSQL transaction, concurrency, idempotency tests pass |
| E6-D | API and paginated movement history/read model | Contract validation and API integration tests pass |
| E6-E | Hardening, reconciliation checks, operational docs | Full CI green; ledger/projection consistency verified |

Each implementation step should be delivered as a reviewable PR. No phase PR is merged without explicit user authorization.

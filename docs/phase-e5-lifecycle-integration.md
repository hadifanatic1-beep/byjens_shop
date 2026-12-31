# Phase E5 — Product ↔ Inventory Lifecycle Integration

Status: **DESIGN BASELINE — implementation is split into reviewable steps.**

This document defines the lifecycle contract between Product and Inventory. It deliberately does not implement stock movements, reservations, transfers, or a shared cross-feature transaction.

## 1. Accepted decisions

1. Product owns Product, ProductVariant, and SellableItem identity.
2. Inventory owns InventoryItem lifecycle state and all warehouse stock.
3. Product and Inventory do not call each other's repositories or use cases directly. Cross-feature communication is through the integration contract and the composition boundary.
4. Each feature owns its own database transactions and connection. There is no shared Unit of Work or cross-feature transaction.
5. Product records an integration event in the same local transaction as every SellableItem identity transition.
6. Delivery is asynchronous and at-least-once. Consumers must be idempotent.
7. Inventory identity lifecycle is monotonic: Active → Retired. A retired identity is never reactivated.
8. Retirement is not physical deletion. Inventory preserves the InventoryItem and its stock rows when a Product or Variant identity is retired. No new stock operations are allowed after Inventory has applied retirement.
9. Physical purge is not part of E5. It requires a future retention policy and must account for stock-movement history and audit requirements.
10. The current Product/Variant stock_quantity fields and their existing guards are not migrated in E5. Inventory remains the target owner of stock; stock ownership migration is a separate, explicitly designed phase.

## 2. Integration contract

The shared contract contains no Product or Inventory aggregate types:

- SellableItemReference: opaque UUID identifying one immutable sellable identity.
- SellableItemLifecycleEvent:
  - event_id: UUID
  - reference: SellableItemReference
  - revision: u8
  - transition: Registered | Retired
  - schema_version: u16
  - occurred_at: DateTime<Utc>

For a given reference, the only legal revisions are:

| Revision | Transition | Meaning |
|---:|---|---|
| 1 | Registered | The identity exists and may be managed by Inventory |
| 2 | Retired | The identity is no longer sellable; Inventory must stop accepting new stock operations |

References are never reused. A new Product/Variant identity receives a new UUID. There is no Unretired transition.

The event is a statement about Product's identity lifecycle, not a command to delete Inventory data. Inventory applies it to its own lifecycle state.

### 2.1 Out-of-order and duplicate delivery

The per-reference revision makes the consumer safe when messages arrive more than once or out of order:

- Applying revision 1 to an absent reference creates an Active InventoryItem at revision 1.
- Applying revision 2 updates an existing item to Retired at revision 2.
- Applying revision 2 to an absent reference creates a Retired tombstone at revision 2. This is necessary when registration delivery was delayed or permanently failed.
- Any event whose revision is less than or equal to the stored revision is a no-op.
- A later revision 1 can never reactivate a revision 2 tombstone.

The consumer records the event ID in an Inventory-owned inbox and applies the lifecycle transition in the same Inventory transaction. The inbox unique key prevents duplicate processing; the per-reference revision check protects against equivalent transitions delivered under a different event ID.

## 3. Product-owned transactional outbox

Product owns the outbox table and writes it using the same connection and transaction that changes Product/Variant/SellableItem rows.

Proposed logical columns:

| Column | Purpose |
|---|---|
| id UUID PK | Event ID |
| subject_id UUID | SellableItem reference; intentionally no FK |
| subject_revision SMALLINT | Monotonic lifecycle revision for this identity |
| event_type TEXT | sellable_item.registered or sellable_item.retired |
| schema_version SMALLINT | Payload contract version |
| payload JSONB | Serialized integration event |
| occurred_at TIMESTAMPTZ | Domain transition time |
| available_at TIMESTAMPTZ | Earliest retry/dispatch time |
| attempts INTEGER | Number of delivery attempts |
| claimed_until TIMESTAMPTZ NULL | Lease expiry for a claimed row |
| claim_token UUID NULL | Fencing token for the current claim |
| delivered_at TIMESTAMPTZ NULL | Successful delivery time |
| dead_lettered_at TIMESTAMPTZ NULL | Terminal failure marker |
| last_error TEXT NULL | Sanitized latest failure |

Required database rules:

- Unique (subject_id, subject_revision), so one identity transition cannot be enqueued twice.
- Check constraints for positive revisions, non-negative attempts, and mutually consistent delivery/claim/dead-letter fields.
- Index pending rows by (available_at, occurred_at, id) with a partial predicate for undelivered, non-dead-lettered rows.
- No FK from outbox to sellable_items, Product, or Variant. Retirement events must survive the cascade that removes the Product-owned identity row.
- The event payload is immutable after insertion. Dispatch metadata may change.

The outbox is not a general-purpose event store. E5 stores only the lifecycle facts needed by Inventory.

## 4. Product transition matrix

All outbox inserts below occur in the same Product-owned transaction as the corresponding database transition.

| Product operation | SellableItem transition | Outbox events |
|---|---|---|
| Create Simple Product | Create Product-owned identity | Registered revision 1 |
| Create first Variant | Retire Product-owned identity; create Variant identity | Product identity Retired revision 2; Variant Registered revision 1 |
| Create another Variant | Create Variant identity | Variant Registered revision 1 |
| Delete a Variant when others remain | Retire that Variant identity | Variant Retired revision 2 |
| Delete last Variant | Retire Variant identity; create Product-owned identity | Variant Retired revision 2; Product identity Registered revision 1 |
| Delete Product | Retire every currently owned Product/Variant identity before cascade deletion | One Retired revision 2 event per identity |

The Product repository must read the exact SellableItem UUIDs before cascading deletes and insert the retirement events before commit. The outbox row is independent of the deleted identity row.

Product creation and variant transitions already create/delete SellableItem rows in local transactions. E5 extends those same transactions; it does not add a second post-commit write.

## 5. Relay and delivery

The relay is an application/infrastructure component at the composition boundary. It does not own Product or Inventory domain rules.

Initial delivery may call the in-process Inventory integration adapter. The contract must not expose a database connection or rely on a shared transaction, so a later broker or HTTP transport can replace the in-process dispatcher without changing either feature's domain/application model.

Claiming protocol:

1. In a short Product database transaction, select eligible rows with row locks and SKIP LOCKED.
2. Set a bounded lease, a fresh claim token, and increment attempts.
3. Commit the claim before invoking Inventory; never hold Product row locks while calling another feature.
4. Dispatch the immutable event.
5. Mark delivered only when the dispatcher reports success and the claim token still matches.
6. On failure, clear the lease and set available_at using bounded exponential backoff with jitter; persist a sanitized error.
7. Expired claims are eligible for another worker. The claim token prevents a stale worker from overwriting a newer claim result.
8. After the configured retry ceiling, move the row to a dead-letter state and expose it for operator inspection/replay.

Events for different references may be dispatched concurrently. Correctness does not depend on global ordering: per-reference revisions make out-of-order delivery safe. A dead-lettered registration followed by a delivered retirement is safe because retirement creates a tombstone. A dead-lettered retirement remains an operationally visible consistency failure and must alert; it must not be silently discarded.

The relay must have bounded batch size, bounded concurrency, request/operation timeouts, and observable pending/oldest-pending/dead-letter metrics. A manual replay must preserve the original event ID and payload.

## 6. Inventory consumer transaction

Inventory owns an inbox table with event_id as its primary key and enough metadata to diagnose the processed event. The consumer delegates one complete event to an Inventory application port; the Postgres implementation owns one Inventory transaction that:

1. Inserts the inbox record (duplicate event ID means successful no-op).
2. Locks or upserts the InventoryItem identified by the opaque SellableItem reference.
3. Applies the event only if its revision is newer than the stored lifecycle revision.
4. Persists lifecycle status and revision.
5. Commits the inbox record and state transition atomically.

InventoryItem gains:

- status: Active | Retired
- lifecycle_revision: u8

The persistence model enforces the same monotonic transition rule. A retired InventoryItem remains present even when it has stock. Existing stock-level foreign keys continue to protect the record.

Inventory application operations that create or increase stock must reject a Retired item. Read operations may continue to expose its historical stock. Stock reduction/issue needed to resolve existing stock remains possible under the later stock-movement policy. E5 does not implement those movement commands.

The current direct register / unregister adapter methods are replaced or narrowed behind the versioned event consumer. In particular, retirement must not call SQL DELETE on inventory_items.

## 7. Consistency and failure semantics

This is eventual consistency, not an atomic cross-feature transaction.

- Product commit guarantees the lifecycle event is durable.
- Inventory may lag until relay delivery succeeds.
- Delivery may happen more than once; Inventory's inbox and revision checks make it safe.
- If Product commits and the process crashes, the outbox row remains available.
- If Inventory commits and the relay crashes before marking the outbox delivered, redelivery is harmless.
- If a worker lease expires while a slow worker is still running, the claim token fences stale completion writes; Inventory still handles duplicate delivery.
- Dead-lettered events require alerting and an operator replay/reconciliation path.

There is necessarily a bounded eventual-consistency window between Product retirement commit and Inventory applying the retirement. During that window Inventory may still regard the item as Active. The relay should run continuously with a short bounded polling interval and alert on age/backlog. If the business later requires the stronger guarantee that no Inventory write can occur after the Product deletion transaction commits, that is a different consistency requirement and needs an explicit synchronous authorization/coordination design; it must not be claimed by this asynchronous design.

## 8. Reconciliation

E5 runs a periodic reconciliation pass every five minutes; it does not join Product and Inventory tables directly:

- Product's durable outbox retains the canonical latest lifecycle fact per SellableItem reference.
- The reconciliation query selects only the latest revision when its outbox event has been delivered.
- Inventory reports status/revision by opaque reference through its repository port.
- If Inventory is missing or behind, the composition-level reconciliation path applies the latest snapshot through an Inventory-owned transaction. It bypasses the inbox because it is repairing state from an already-delivered durable fact, not accepting a new delivery.
- Revision-conditional upsert and the database monotonicity trigger prevent stale snapshots from reactivating a retired identity.
- Reconciliation never deletes InventoryItems or stock rows; checked/repaired counts are emitted as structured logs.

Because Product physically deletes identity rows today, Product must retain the lifecycle fact needed for reconciliation in durable outbox/event history. E5 must not prune delivered outbox rows until the retention/reconciliation policy is defined.

## 9. Locking and transaction boundaries

- Product transaction owns Product rows, SellableItem rows, and its outbox inserts.
- Inventory transaction owns InventoryItem rows, inbox inserts, and lifecycle updates.
- Relay claim/ack transactions are short and Product-owned.
- No transaction spans Product and Inventory.
- No Inventory repository or use case is injected into Product repositories/use cases.
- No Product repository or use case is injected into Inventory.
- Composition wiring is the only place that knows both adapters.
- The relay releases Product database locks before invoking the Inventory consumer.

Existing Product lock order (ProductType → Product → Variant) remains unchanged. Outbox inserts occur after the relevant identity state is determined while those locks are held. Inventory lifecycle updates lock only Inventory-owned rows.

## 10. Scope boundaries and implementation sequence

### E5-A — Contract and design
- This document is the accepted architecture baseline.
- Finalize shared event value objects and serialization contract.
- Add no runtime behavior.

### E5-B — Atomic Product outbox
- Add Product-owned outbox migration, Diesel schema/models/repository support.
- Extend Product and Variant transactions for the transition matrix in §4.
- Add PostgreSQL tests proving identity changes and outbox facts commit/rollback together.

### E5-C — Inventory lifecycle and consumer
- Add Active/Retired and lifecycle revision to InventoryItem.
- Add Inventory inbox and atomic idempotent event application.
- Add tests for duplicates, out-of-order events, tombstones, retired stock preservation, and rejection of stock-increasing operations.

### E5-D — Relay, composition, operations, and end-to-end tests
- Add leased outbox relay, retry/backoff, dead-letter handling, metrics/logging, and manual replay.
- Wire relay and Inventory consumer at the composition boundary.
- Add PostgreSQL-backed end-to-end and concurrency tests, including crash-after-consumer-commit redelivery and expired-lease fencing.

Out of scope for all E5 steps: stock movement ledger, reservations, warehouse transfers, inventory availability/read models, Product stock-field removal, and automatic physical purge.


## 10. Implementation notes

The first implementation pass adds:

- A Product-owned `product_sellable_item_outbox` table with immutable event payloads, per-reference revision uniqueness, claim leases, fencing tokens, retry metadata, and dead-letter state.
- Transactional outbox writes for Simple Product creation/deletion and all Variant transitions. Product and Variant writes do not call Inventory.
- Inventory-owned `inventory_lifecycle_inbox` and `inventory_items.status/lifecycle_revision`.
- An atomic Inventory consumer transaction. Inbox deduplication and the revision-conditional PostgreSQL upsert commit together. A revision-2 event arriving first creates a Retired tombstone; a later revision-1 event cannot reactivate it.
- An application-boundary relay. It claims a bounded batch with `FOR UPDATE SKIP LOCKED`, commits the claim, releases the Product connection before dispatch, and fences acknowledgements with the claim token.
- Retry delay uses bounded exponential backoff (maximum 300 seconds) with a small random jitter. Rows are dead-lettered after 12 attempts. The original event ID and payload remain unchanged.

The relay starts with the application process and is safe to run in multiple instances. It dispatches sequentially within each claimed batch. It also reconciles latest delivered lifecycle snapshots every five minutes and emits outbox health logs every minute (pending count, oldest pending age, and dead-letter count).

### 10.1 Manual dead-letter replay

After an operator has inspected and corrected the cause of a failed delivery, replay the original event without changing its event ID or payload:

```sql
UPDATE product_sellable_item_outbox
SET dead_lettered_at = NULL,
    attempts = 0,
    available_at = NOW(),
    claimed_until = NULL,
    claim_token = NULL,
    last_error = NULL
WHERE id = '<event-uuid>'
  AND dead_lettered_at IS NOT NULL
  AND delivered_at IS NULL;
```

This is safe because Inventory deduplicates by event ID and independently enforces the per-reference lifecycle revision. Do not edit `payload`, `id`, `subject_id`, or `subject_revision`.

### 10.2 Remaining operational hardening

Before production traffic depends on E5, add dashboards/alerts for the structured health logs, expired claims, and delivery latency; add an operator workflow for dead-letter replay; and define retention procedures before pruning delivered outbox or inbox rows.

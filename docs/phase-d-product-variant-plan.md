# Phase D Plan (REVISED v3) — ProductVariant

Status: **PLANNING ONLY — awaiting approval before implementation.** Supersedes
prior drafts. Round-1 decisions (D-A…D-E, concurrency protocol) and Round-2
clarifications (tx/connection ownership, complete axis-mutation coverage,
stock-guarded deletion, Archived-type lifecycle, SKU casing) incorporated below.

## 0. Decisions incorporated

| ID | Decision |
|---|---|
| D-A | First Variant creation rejected (`PRODUCT_HAS_AXIS_VALUES`) while the product carries Product-level axis values. No automatic value movement. |
| D-B | Combinations immutable; change = delete + create. Only `sku`/`price_minor`/`stock_quantity` updateable. |
| D-C′ | SKU: trim → empty ⇒ `None` → ≤64 chars → **original casing preserved** in storage/responses; uniqueness case-insensitive via DB `lower(sku)` expression index (§5.3). (Supersedes the lowercase-storage variant.) |
| D-D | No grandfathering: axis-set changes rejected while the type has Products with Variants (§4). |
| D-E | Dedicated Variant error codes (§8). |
| Concurrency | Uniform row-lock protocol; **no cross-feature transaction sharing exists or is claimed** — §3 specifies exactly who owns each tx/connection and how ports participate. |
| Deletion | Variant with `stock_quantity > 0` cannot be deleted (`VARIANT_HAS_STOCK`); reduce stock to 0 first (§7.2). |
| Archived type | Create Variant prohibited; update/delete of existing Variants allowed; axis changes prohibited while Variants exist (§7.3). |
| §0 prev. | Remove Phase C `created_at` millisecond staggering (ordering is not a membership requirement); `(created_at, category_id)` remains a deterministic tie-break only. Folds into step 1 of §10. |

Preserved: `ProductTypeCatalog` = applicability/axis authority; `AttributeCatalog`
= definitions/option validation; Product-owned shared currency; Variant inside
the Product feature; canonical order-independent combination identity; DB
constraints as final duplicate protection; Category/filter boundaries untouched.

---

## 1. Aggregates and repository boundaries

### 1.1 `ProductVariant` aggregate (Product feature)

`id`, `product_id`, `sku: Option<String>` (trimmed, original case, §5.3),
`price_minor >= 0`, `stock_quantity >= 0`, `combination: Vec<{attribute_id, option_id}>`
(canonical order; completeness vs. current axes validated at creation only),
timestamps. Domain mutators: `change_price`, `change_stock_quantity`,
`change_sku`. **No combination mutator (D-B).** `Product` aggregate unchanged;
mode derived from Variant existence (§2).

### 1.2 Ports and transaction ownership

The governing rule for this round: **every write operation is executed by
exactly one repository implementation, in one transaction, on one pooled
connection. That repository owns the transaction.** Consumer-port adapters
never join another feature's transaction and never share its connection;
ports are *invoked* during the lock-holding window (§3.2) — serialization
comes from row locks, never from connection sharing.

| Operation | Tx owner (component) | Connection | Port invocations |
|---|---|---|---|
| Create Variant | `PostgresProductVariantRepository::insert` | 1 (its tx) | pre-tx: `ProductTypeCatalog::product_type_snapshot`, `AttributeCatalog::validate_attribute_values` (UC). In-tx under locks: `ProductTypeCatalog::product_type_snapshot` again via guard (§3.2) |
| Delete Variant | `PostgresProductVariantRepository::delete` | 1 | none (in-tx re-reads are own-table) |
| Update Variant | `PostgresProductVariantRepository::update` | 1 | none |
| Product update (details/set/remove value) | `PostgresProductRepository::update` | 1 | pre-tx: snapshot (Set flow). In-tx: none (own tables + axes param, §3.3) |
| Attach axis link | `PostgresProductTypeRepository::attach_attribute` | 1 | pre-tx: `AttributeCatalog` snapshot (UC, existing). In-tx under lock: status re-read + `ProductVariantCatalog::has_variants_for_product_type` via guard (§3.2) |
| Detach axis link | `PostgresProductTypeRepository::detach_attribute` | 1 | in-tx under lock: status re-read + same guard |
| ProductType lifecycle (activate/archive/update-details) | `PostgresProductTypeRepository::update` | 1 | **already** `FOR UPDATE`-locked today (verified in current impl) — adopted into the protocol unchanged (§4.1) |
| Attach/detach non-axis link | same repos | 1 | none added |

Hexagonal integrity: application layers depend only on consumer ports
(`ProductTypeCatalog`, `AttributeCatalog`, `ProductVariantCatalog`,
`ProductVariantRepository`, `ProductRepository`) — all unchanged in kind.
Infrastructure implementations execute SQL on their tx connection; the only
foreign-table SQL anywhere is (a) lock-only `SELECT … FOR UPDATE` on
`product_types` by Product infra (no domain data read — data comes via the
guard port), and (b) reads of Product's **own** tables. The guard pattern
(repo method receives `&dyn` consumer port and invokes it inside the tx) keeps
the foreign *decision* behind the port while the *lock* — a DB coordination
primitive, not a repository access — is taken by the tx owner. Alternatives
considered and rejected: a cross-feature UnitOfWork/shared tx (would invert
feature dependencies and couple all repos to one connection provider);
`pg_advisory_xact_lock` keyed by type id (viable fallback — equivalent
semantics, no foreign-row touch — but less discoverable in `pg_locks` and adds
a hash-namespace convention; row locks chosen, advisory remains a drop-in
substitute if reviewers prefer zero foreign-table SQL).

New/changed port surface:

- **New** Product port `ProductVariantRepository`:
  `insert(variant, guard: &dyn ProductTypeCatalog)`, `update(variant)`,
  `delete(product_id, variant_id)`, `find_by_id(product_id, variant_id)`,
  `list_by_product`, `list_by_products`, `has_variants(product_id)`,
  `has_variants_for_product_type(product_type_id)`.
  Error enum incl. `ProductHasAxisValues`, `VariantAxesChanged`,
  `ProductTypeNotActive`, `DuplicateCombination`, `DuplicateSku`,
  `VariantHasStock`.
- **Changed** `ProductRepository::update(product, variant_axis_ids: &[AttributeId])`
  (§3.3). Callers: Set passes snapshot axes; UpdateDetails/Remove pass `&[]`.
- **New** ProductType port `ProductVariantCatalog::has_variants_for_product_type`
  + adapter `integrations/product_type_product/` over Product's
  `ProductVariantRepository` (composition-boundary ACL, as elsewhere).
- **Changed** ProductType repo `attach_attribute`/`detach_attribute`: gain a
  `guard: &dyn ProductVariantCatalog` parameter, invoked inside their txs
  (§3.2, §4). Use cases wire the adapter; they perform **no** separate
  pre-check (single authoritative in-tx check — no check/act window at all).

### 1.3 Use cases

Product: `CreateProductVariant`, `GetProductVariant`, `ListProductVariants`,
`UpdateProductVariant` (sku/price/stock), `DeleteProductVariant`; combination
builder service (mirror of `attribute_value_validation.rs`).
ProductType: Attach/Detach unchanged except wiring the guard + new error mapping.

---

## 2. ER diagram

```
product_types ──< product_type_attributes ──> attributes      (axes = is_variant_axis links)
     ▲                    ▲
     │ lock-only FOR UPDATE (Variant create tx, §3.2)
products ──────< product_variants ──< variant_attribute_options ──> attribute_options
   │  ▲              │  UNIQUE (product_id, combination_key)
   │  │ product_type_id (immutable)   UNIQUE (lower(sku)) WHERE sku IS NOT NULL
   └──< product_categories >── categories        (Phase C; untouched)
categories ──< category_attribute_filters >── attributes   (Phase B; untouched)
```

Mode: `Variable ⇔ EXISTS product_variants row for the product` (derived, no column).

---

## 3. Transaction, connection and locking model

### 3.1 Principles

1. **One tx, one connection, one owner** per write (§1.2 table). Pool size is
   10 (`DEFAULT_POOL_MAX_SIZE`); a guard invocation borrows a second
   connection briefly for a lock-free SELECT — no deadlock surface.
2. **Global lock order:** `product_types` row → `products` row → Variant rows
   (optimistic `updated_at`). No operation deviates; hence no lock cycle.
3. **Ports are invoked, never joined:** a guard call runs on the adapter's own
   pooled connection (READ COMMITTED SELECT, takes no locks) *while the tx
   owner's connection holds the row lock*. Safety derives from lock exclusion:
   writers that could invalidate the guard's answer are blocked on the held
   lock for the whole window. Uncommitted writes of blocked writers do not
   exist yet; committed writes before lock acquisition are visible to the
   guard's SELECT.
4. **Everything the guard/UC decided pre-tx that a concurrent writer could
   invalidate is rechecked in-tx** (axes, type status, axis values, stock,
   existence) — pre-tx port calls exist only for cheap, precise early errors
  and catalog validation, which cannot run inside a tx.

### 3.2 The two cross-feature coordinations, step by step

**Variant create** — tx owner `PostgresProductVariantRepository::insert`:
① (conn A) `SELECT id FROM product_types WHERE id=$1 FOR UPDATE` — lock-only,
no data honored from it; ② (conn A) `SELECT … FROM products WHERE id=$2
FOR UPDATE`; ③ (conn B, guard) `product_type_snapshot(type_id)` → recheck:
type Active, axis set == combination's attribute set exactly (else
`VariantAxesChanged`), ≥1 axis; ④ (conn A) stored-axis-values check on
Product's own `product_attribute_values` ∩ current axes (D-A); ⑤ insert
Variant + options on conn A; unique violations → 409s. Axis mutations (§4)
take the same type-row lock, so axes/type-status are stable between ③ and
commit; creators that queued at ① recheck against post-change state at ③.

**Axis attach/detach** — tx owner `PostgresProductTypeRepository`
(currently single statements; both gain tx + lock under Phase D):
① (conn A) lock `product_types` row `FOR UPDATE` and re-read the type row on
conn A — Archived ⇒ rollback + `PRODUCT_TYPE_ARCHIVED` (authoritative in-tx
version of today's UC pre-check, which remains as an advisory fast-path);
② attach: if `is_variant_axis` → (conn B, guard)
`has_variants_for_product_type` → true ⇒ rollback +
`ProductTypeHasVariants`; detach: read the link row on conn A — if
`is_variant_axis` → same guard check; ③ write link change on conn A.
Lifecycle mutations (activate/archive/update-details) already acquire this
exact lock inside `PostgresProductTypeRepository::update` today — see §4.1
for the audit and the resulting serialization guarantees.
Creators block at their ① until this tx commits; deletions (no type lock)
only shrink the Variant set — guard false-positives (spurious rejection while
a concurrent delete is in flight) are safe-direction, guard-after-delete
commits are safe because post-commit creators recheck at their ③.

### 3.3 Product-row protocol (`PostgresProductRepository::update`)

Existing wholesale-update tx gains, up front: `SELECT … FOR UPDATE` on the
product row, then **I1** (Variants exist ∧ price/stock/currency changed vs.
locked row ⇒ `ProductIsVariable`) and **I2** (Variants exist ∧ new values ∩
`variant_axis_ids` ≠ ∅ ⇒ `ProductIsVariable`), both evaluated on locked,
in-tx state. Variant create/delete take the same product-row lock (§3.2 ② /
delete tx), so boundary races linearize: the loser re-reads and fails with the
precise 422. Variant *update* (price/stock/sku) takes no product lock — it
cannot affect the boundary or axes; its races are per-Variant optimistic only.

### 3.4 Locking matrix (complete)

| Operation | product_types row | products row | Variant row | In-tx invariants |
|---|---|---|---|---|
| Create Variant | FOR UPDATE (1st) | FOR UPDATE (2nd) | insert | type Active; axes exact (guard re-read); no stored axis values; combo/SKU unique (DB) |
| Delete Variant | — | FOR UPDATE | delete (+cascade) | stock = 0 (§7.2); belongs to product |
| Update Variant (sku/price/stock) | — | — | optimistic | exists; not concurrently modified |
| Product update (details/set/remove value) | — | FOR UPDATE | EXISTS read | I1, I2 (§3.3); optimistic product check |
| Create Product | — | insert | — | Simple at birth |
| Delete Product | — | delete | cascade | — |
| Attach axis link | FOR UPDATE | — | guard EXISTS | type not Archived (in-tx re-read); no Variants for type (D-D) |
| Detach axis link | FOR UPDATE | — | guard EXISTS | type not Archived (in-tx re-read); no Variants for type (D-D) |
| Attach/detach non-axis link | (lock taken, guard skipped) | — | — | unchanged semantics |
| ProductType archive/activate/update details | FOR UPDATE (**existing** in `update()`) | — | — | status transition serialized vs Variant create + axis ops (§4.1); archive blocks future Variant *creates* (§7.3) |
| Category / filter ops | — | — | — | untouched |

---

## 4. Axis-configuration mutations: complete inventory

Inspection of the actual ProductType API (`route.rs`, use cases, repository
port + impl) — the **only** writers of `product_type_attributes` anywhere are
`attach_attribute` (INSERT) and `detach_attribute` (DELETE) in
`PostgresProductTypeRepository`. There is **no** link-flag update endpoint and
**no** bulk/replace endpoint. Complete path inventory:

| # | Operation | Changes axis set? | Guard |
|---|---|---|---|
| 1 | `POST /product-types/{id}/attributes/{attr}` with `is_variant_axis=true` (attach) | **adds axis** | ✅ §3.2 axis path (lock + guard in-tx) |
| 2 | `DELETE /product-types/{id}/attributes/{attr}` where link `is_variant_axis=true` (detach) | **removes axis** | ✅ §3.2 axis path (flag read in-tx under lock) |
| 3 | Flip `false→true` | adds axis | no direct endpoint; = detach (non-axis, unguarded) + attach-axis (guarded, row 1) — the guarded step blocks if Variants exist |
| 4 | Flip `true→false` | removes axis | = detach-axis (guarded, row 2) + attach non-axis — blocked at step 1 while Variants exist |
| 5 | Attach with `is_variant_axis=false` | no | unguarded (cannot invalidate combinations) |
| 6 | Detach non-axis link | no | unguarded |
| 7 | Activate/archive type, update details | no | unchanged |

Rows 3–4 are covered compositionally **because** of rows 1–2; no additional
endpoint exists to guard. All guarded paths share the §3.2 protocol with
Variant creation (same type-row lock, opposite sides), race-free per §4 proof
in v2 §4.3, unchanged: lock winner commits first; the loser either sees the
Variants (axis side) or rechecks fresh axes (create side, `VARIANT_AXES_CHANGED`).

### 4.1 ProductType lifecycle coordination and bypass audit

Inspected paths that change `product_types.status` (domain transitions:
`activate` Draft→Active only; `archive` Draft|Active→Archived; no
Active→Draft path exists):

| Path | Endpoint / UC | Repository method | Lock today | Phase D |
|---|---|---|---|---|
| Create type | `POST /product-types` / CreateProductType | `insert` (writes initial Draft row) | n/a (new row) | unchanged |
| Activate | `POST /{id}/activate` | `update()` | ✅ `FOR UPDATE` + optimistic check (existing) | unchanged — already in protocol |
| Archive | `POST /{id}/archive` | `update()` | ✅ same | unchanged — already in protocol |
| Update details | `PATCH /{id}` | `update()` | ✅ same | unchanged — status carried unchanged |
| Attach link | `POST /{id}/attributes/{attr}` | `attach_attribute` | ❌ single INSERT | tx + FOR UPDATE + in-tx status re-read (+ guard if axis) |
| Detach link | `DELETE /{id}/attributes/{attr}` | `detach_attribute` | ❌ single DELETE | tx + FOR UPDATE + in-tx status re-read (+ guard if axis) |

**Bypass audit:** `grep` over `src/` for writes to `product_types` finds
exactly two statements, both in `PostgresProductTypeRepository` (`insert`,
`update`). No other repository, endpoint, use case, or feature writes the
table or its `status` (the read repository and all consumers are read-only;
Product-side Variant creation only *locks* the row). Domain `reconstitute`
sets status from stored rows (read path). Conclusion: with attach/detach
upgraded as above, **every** status mutation serializes on the type-row lock
— there is no bypass path.

**Serialization behavior** (all pairs linearize on the type-row lock; lock
order §3.1 unchanged — lifecycle/axis txs take only the type row, Variant
create takes type→product):

- *Create ∥ Archive (create first):* create locks type row, guard re-reads
  Active → Variant commits while Active; archive then proceeds. Legal:
  archival with existing Variants is permitted (§7.3); only creation is gated.
- *Archive ∥ Create (archive first):* create's guard re-read (under its own
  lock acquisition, after archive commits) sees Archived → 422
  `PRODUCT_TYPE_NOT_ACTIVE`. No Variant can appear against an Archived type.
- *Status change ∥ axis attach/detach:* attach-first → commits (incl. guard
  check if axis), archive/activate then applies on the new link state;
  status-first → attach/detach in-tx re-read fails with
  `PRODUCT_TYPE_ARCHIVED` (archive) or proceeds against Draft under existing
  attach rules (activate is Draft→Active only and cannot make a non-Archived
  type Archived). Either order leaves links consistent with the final status.
- *Activate ∥ Create:* symmetric to archive — queued create re-reads Active
  and proceeds, or create-first fails 422 against Draft. Both legal.

---

## 5. Migration and schema

Migration `2026-12-27-160000_create_product_variants` (up/down; no backfill):

- `product_variants(id PK, product_id FK→products ON DELETE CASCADE,
  sku VARCHAR(64) NULL, combination_key TEXT NOT NULL,
  price_minor BIGINT CHECK ≥ 0, stock_quantity BIGINT CHECK ≥ 0,
  created_at, updated_at TIMESTAMPTZ NOT NULL,
  UNIQUE (product_id, combination_key))`
- `variant_attribute_options(variant_id FK→product_variants ON DELETE CASCADE,
  attribute_id, option_id, PK (variant_id, attribute_id),
  FK (attribute_id, option_id) → attribute_options (attribute_id, id) ON DELETE RESTRICT)`
  (same composite pattern as `product_attribute_values`).
- Indexes: `product_variants(product_id)`;
  `variant_attribute_options(attribute_id)`, `(option_id)` (Phase E);
  `CREATE UNIQUE INDEX uq_product_variants_sku_ci ON product_variants
  (lower(sku)) WHERE sku IS NOT NULL`.
- `schema.rs`: both tables + joinables + allowance.

### 5.2 Canonical key

Pairs `"<attribute_id>:<option_id>"` (lowercase hyphenated UUIDs) sorted by
`attribute_id`, joined `";"`. Immutable after creation (D-B). Order-independent
by construction; shuffled duplicate input → same key → 409.

### 5.3 SKU policy (revised)

Domain normalization: **trim → empty ⇒ `None` → length ≤ 64 chars** (counted in
chars). **Casing is not folded**: the trimmed original-case string is stored
and echoed in responses (`IPHONE-256` stays `IPHONE-256`). Uniqueness is
case-insensitive at the DB only: partial unique index on `lower(sku)`, so
`IPHONE-256` and `iphone-256` collide (`VARIANT_SKU_ALREADY_EXISTS`, 409)
while the winning row keeps its casing. Multiple `None` SKUs coexist. No
application-level pre-check (would race); the index is authoritative. ASCII
`lower()` semantics; non-ASCII case folding out of scope.

---

## 6. AttributeCatalog validation (unchanged contracts)

Combination builder at create: duplicate attribute → `VARIANT_DUPLICATE_ATTRIBUTE`;
non-axis attribute → `VARIANT_ATTRIBUTE_NOT_AXIS`; missing axis →
`VARIANT_COMBINATION_INCOMPLETE`; zero axes on type →
`PRODUCT_TYPE_HAS_NO_VARIANT_AXES`; then batch `validate_attribute_values`
(Attribute owns exists/active/belongs/active-option). Rendering uses the
historical `attribute_details` read.

---

## 7. Ownership, lifecycle, deletion

### 7.1 Price/stock/currency

Simple: Product owns all three (unchanged). Variable: Variants own
price/stock; currency Product-owned/shared (D10) and **write-locked** while
Variants exist. Product price/stock/currency PATCH → I1 422
`PRODUCT_IS_VARIABLE` (§3.3). No transfers in either transition direction.

### 7.2 Variant deletion and stock (new rule)

A Variant with `stock_quantity > 0` **cannot be deleted**: the delete tx
(product-row lock held) re-reads the Variant on conn A and rejects with
`422 VARIANT_HAS_STOCK` ("reduce stock to zero before deleting") unless stock
is exactly 0. There is no force flag. Deleting the last (zero-stock) Variant
restores Simple mode, inventory discarded with the Variant (approved D-rule).
PATCH stock→0 then DELETE is the explicit two-step. (Concurrent stock-raise
vs delete: update is optimistic on the Variant row; delete re-reads under the
product lock — a stock raise committed first makes the delete fail with
`VARIANT_HAS_STOCK`; delete first makes the update fail NotFound/Conflict.
No silent loss either way.)

### 7.3 ProductType lifecycle vs Variants (explicit policy)

| Type status | Create Variant | Update Variant (sku/price/stock) | Delete Variant | Axis attach/detach | Reads |
|---|---|---|---|---|---|
| Draft | ❌ (type must be Active; in-tx guard recheck) | ✅ allowed | ✅ allowed (stock rule §7.2) | guarded per §4; attach-as-axis on Draft type follows existing attach rules | ✅ |
| Active | ✅ | ✅ | ✅ (stock rule) | guarded per §4 | ✅ |
| Archived | ❌ prohibited | ✅ **allowed** | ✅ **allowed** (stock rule) | attach blocked by existing Archived check; detach-axis additionally guarded while Variants exist | ✅ |

Rationale: lifecycle status gates *new commitments* against the type
(creation), never the management of already-committed operational data
(corrections, stock movements, removal). Variant update/delete therefore
never consult the type at all.

---

## 8. API changes

New endpoints (existing admin-key auth):

| Method & path | Purpose |
|---|---|
| `POST /products/{id}/variants` | Create (`options[]`, `sku?`, `price_minor`, `stock_quantity`) → 201 |
| `GET /products/{id}/variants` | List → 200 |
| `GET /products/{id}/variants/{variant_id}` | Detail → 200 |
| `PATCH /products/{id}/variants/{variant_id}` | `sku?`/`price_minor`/`stock_quantity` only → 200 |
| `DELETE /products/{id}/variants/{variant_id}` | → 204 (422 if stock > 0) |

`ProductDetails`/`ProductResponse` gain derived `mode` + embedded `variants`
(batch-loaded; `combination_key` never exposed). Behavior changes on existing
endpoints: axis-attach/detach → 422 `PRODUCT_TYPE_HAS_VARIANTS` when Variants
exist; product price/stock/currency PATCH and axis-value SET → 422
`PRODUCT_IS_VARIABLE` while Variable.

Error codes (new): `VARIANT_NOT_FOUND` 404 · `VARIANT_DUPLICATE_ATTRIBUTE` 422 ·
`VARIANT_ATTRIBUTE_NOT_AXIS` 422 · `VARIANT_COMBINATION_INCOMPLETE` 422 ·
`PRODUCT_TYPE_HAS_NO_VARIANT_AXES` 422 · `PRODUCT_HAS_AXIS_VALUES` 422 ·
`PRODUCT_IS_VARIABLE` 422 · `PRODUCT_TYPE_HAS_VARIANTS` 422 ·
`VARIANT_AXES_CHANGED` 422 · `VARIANT_HAS_STOCK` 422 ·
`VARIANT_COMBINATION_ALREADY_EXISTS` 409 · `VARIANT_SKU_ALREADY_EXISTS` 409 ·
`VARIANT_CONCURRENTLY_MODIFIED` 409. Reused: `PRODUCT_NOT_FOUND`,
`PRODUCT_TYPE_NOT_FOUND`, `PRODUCT_TYPE_NOT_ACTIVE`, `ATTRIBUTE_NOT_FOUND`,
`ATTRIBUTE_NOT_ACTIVE`, `ATTRIBUTE_OPTION_NOT_FOUND`,
`ATTRIBUTE_OPTION_NOT_ACTIVE`, `PRODUCT_CONCURRENTLY_MODIFIED`,
`PRODUCT_TYPE_ARCHIVED` (existing attach/detach).

---

## 9. Test plan (incl. concurrency & lifecycle)

**Unit:** canonical key (permutations equal); combination builder (dup/non-axis/
incomplete/no-axes/catalog pass-through via mocks); SKU (trim, empty→None,
>64 reject, **casing preserved**); Variant domain bounds; axis-guard wiring
(attach axis with guard invoked → 422 path; non-axis attach skips guard);
delete-stock pre-check mapping.

**Integration (DB), sequential:** Variant CRUD roundtrip + cascades (Product
delete cascades Variants/options; Variant delete cascades options); shuffled
duplicate combination → 409; SKU `IPHONE-256` then `iphone-256` → 409 with
original casing retained on the stored row; multiple `None` SKUs; D-A block
then value-removal then create; Variable locks (I1/I2: price/stock/currency
PATCH 422, axis SET 422, non-axis SET/remove/detail PATCH still OK);
last-Variant→Simple restoration; §7.2 (delete with stock>0 → 422 intact;
PATCH stock 0 → delete OK); §7.3 lifecycle matrix (Archived type: create 422,
update OK, delete OK; Draft: create 422); D-D sequential (attach-axis 422,
detach-axis 422, non-axis attach/detach OK, flip-attempt blocked at guarded
step, axis ops allowed after last Variant deleted); composite-FK raw-insert
rejection; `mode`/embedded variants in detail + list responses.

**Concurrency (real DB, `tokio::join!`, independent connections):**
1. Create ∥ create same combination (shuffled): exactly one succeeds.
2. Create ∥ create same SKU different casing/combinations: exactly one 409.
3. Create ∥ attach-axis: legal serial outcome only — never Variant-exists ∧
   incomplete-under-final-axes (either attach 422, or create 422
   `VARIANT_AXES_CHANGED`, or create complete under new axes).
4. Create ∥ detach-axis: symmetric.
5. Set-axis-value ∥ first-create: NOT(axis value stored ∧ Variants exist).
6. Price-PATCH ∥ first-create: matches one legal serialization
   (PATCH-won-then-create, or create-won + PATCH 422 `PRODUCT_IS_VARIABLE`).
7. Stock-raise ∥ delete (stock 0): either delete wins (update NotFound/
   Conflict) or raise wins (delete 422 `VARIANT_HAS_STOCK`) — never silent loss.
8. Last-delete ∥ price-PATCH: consistent serialization as in (6).
9. Create ∥ archive (both launch orders via join): outcome is one of
   (Variant created ∧ type Archived afterwards) or (create 422
   `PRODUCT_TYPE_NOT_ACTIVE` ∧ no Variant) — never Variant-created-against-
   Archived.
10. Attach-axis ∥ archive: either attach commits then archive applies, or
    attach fails `PRODUCT_TYPE_ARCHIVED`; final link state matches the winner.
11. Activate ∥ create (type starts Draft): either create 422 (Draft observed)
    or create succeeds after activation commits — never succeeds against Draft.

## 10. Implementation sequence (upon approval)

1. Pre-step: remove Phase C `created_at` staggering (+ set-comparison test
   assertions); own commit, CI green.
2. Migration + `schema.rs`.
3. Domain: `ProductVariant`; `ProductDetails` mode/variants.
4. Ports: `ProductVariantRepository` (+guard-param insert), `ProductRepository::update`
   axes param + I1/I2 + product-row lock, ProductType `ProductVariantCatalog` +
   adapter, attach/detach guard params; state wiring.
5. Application: combination builder, Variant use cases, axis guard wiring,
   Set/Update fast-paths (authoritative checks in repos per §3).
6. HTTP: variant endpoints/responses/errors; product response fields.
7. Tests per §9.
8. README (variants, SKU policy §5.3, lifecycle §7.3, breaking changes).
9. Temp-CI cycles → plain-CI closeout → report. Phase D only; Phase E untouched.

# Phase D Plan (REVISED) — ProductVariant

Status: **PLANNING ONLY — revised per review decisions D-A…D-E; awaiting approval
before implementation.** Supersedes the previous draft of this document.

## 0. Review decisions incorporated

| ID | Decision |
|---|---|
| D-A | First Variant creation is **rejected** (`PRODUCT_HAS_AXIS_VALUES`) while the Simple Product still carries Product-level values for axis attributes. No automatic moving/distribution of values. |
| D-B | Combinations are **immutable** after creation. A combination change = delete + create. Only `sku`, `price_minor`, `stock_quantity` are updateable on a Variant. |
| D-C | SKU contract: trim → empty becomes `None` → max 64 chars → **case-insensitive** global uniqueness, enforced by domain normalization *and* a database expression index (policy in §5.3). |
| D-D | **No grandfathering.** Axis configuration (attach-as-axis / detach-axis-link) is rejected while any Product of that ProductType has Variants (`PRODUCT_TYPE_HAS_VARIANTS`, 422) — via a ProductType-owned consumer port, concurrency-safe under the §4 lock protocol. |
| D-E | Dedicated Variant error codes throughout (§8); no reuse of generic applicability codes for Variant APIs. |
| Concurrency | The earlier "benign races" claim is withdrawn. §3 defines a uniform Product-row locking protocol for **every** Simple/Variable boundary operation, plus ProductType-row locking for axis coordination (§4). |
| §0 prev. | `created_at` staggering removal (Phase C follow-up): ordering is not a requirement for category membership; remove millisecond staggering, keep `(created_at, category_id)` as a deterministic tie-break only. Folds into the pre-implementation micro-change (§9 step 1). |

Preserved unchanged: `ProductTypeCatalog` = applicability/axis authority;
`AttributeCatalog` = definitions & option validation; Product-owned shared
currency; Variant inside the Product feature; canonical, order-independent
combination identity; DB constraints as final dup protection; Category and
Category-filter boundaries untouched by Variants.

---

## 1. Updated aggregate and repository boundaries

### 1.1 `ProductVariant` aggregate (inside the Product feature)

Fields: `id`, `product_id`, `sku: Option<String>` (normalized, §5.3),
`price_minor: i64 >= 0`, `stock_quantity: i64 >= 0`,
`combination: Vec<VariantAttributeOption { attribute_id, option_id }>`
(canonical order, exactly one option per axis — completeness vs. the *current*
axis set is validated at creation, §3/§4), `created_at`, `updated_at`.

Domain API:

- `create(...)` — validates price/stock bounds, SKU normalization, combination
  structural rules (non-empty, no duplicate attribute). Axis completeness and
  catalog validation are application-layer concerns (they need the ProductType
  snapshot and AttributeCatalog), exactly like Product attribute values today.
- `reconstitute(...)` — same structural checks on load.
- Mutators: `change_price`, `change_stock_quantity`, `change_sku(Option<String>)`
  (D-B: **no** combination mutator exists).
- `combination_key()` — derived canonical string (§5.2), also stored.

`Product` aggregate: **no changes**. Mode is derived from Variant existence
(§2); Product knows nothing about axes (unchanged Phase-A boundary).

### 1.2 Ports

Product feature (unchanged existing ports `ProductTypeCatalog`,
`AttributeCatalog` — no signature changes; snapshot already carries
`is_required`/`is_variant_axis`):

- **New** `ProductVariantRepository` (Product-owned outbound port):
  `insert(variant, product_type_id)`, `update(variant)`,
  `delete(product_id, variant_id)`, `find_by_id(product_id, variant_id)`,
  `list_by_product(product_id)`, `list_by_products(product_ids)`,
  `has_variants(product_id)`, `has_variants_for_product_type(product_type_id)`.
  `insert` is the transactional, lock-owning operation of §3.2/§4.3.
  Own error enum `ProductVariantRepositoryError { NotFound, Conflict,
  DuplicateCombination, DuplicateSku, ProductTypeNotActive,
  ProductHasAxisValues, VariantAxesChanged, InvalidStoredData, Storage }`.
- **Changed** `ProductRepository::update(product, variant_axis_ids: &[AttributeId])`
  — gains the §3.3 authoritative boundary checks (callers: UpdateProductDetails
  and RemoveProductAttributeValue pass `&[]`; SetProductAttributeValue passes
  the snapshot's axis ids). Internal signature only.

ProductType feature:

- **New consumer port** `ProductVariantCatalog` (ProductType-owned):
  `has_variants_for_product_type(product_type_id) -> Result<bool, ProductVariantCatalogError>`
  — the D-D application contract. Adapter lives at the composition boundary:
  `integrations/product_type_product/` wrapping Product's
  `ProductVariantRepository::has_variants_for_product_type` (same ACL pattern as
  `category_product_type`, `product_product_type`). No feature touches another
  feature's repository directly.
- Attach/Detach use cases gain this port as a third dependency (fast-path check,
  §4.2); the authoritative recheck happens under lock in the repository (§4.2).

### 1.3 Use cases (Product feature)

- `CreateProductVariant`, `GetProductVariant`, `ListProductVariants`,
  `UpdateProductVariant` (price/stock/sku only), `DeleteProductVariant`.
- New combination builder (application service mirroring
  `attribute_value_validation.rs`): completeness/axis/dedupe checks →
  batch `AttributeCatalog` validation (§6).
- `UpdateProductDetails` / `SetProductAttributeValue`: existing flows gain the
  §3.3 guard (authoritative check inside `ProductRepository::update`; UC-level
  checks remain only as fast-fail where the data is already at hand — Set
  already loads the snapshot).

---

## 2. ER diagram

```
product_types ──< product_type_attributes ──> attributes
   (axes = links WHERE is_variant_axis)               │
                                                       │  (attribute_id, option_id)
products ──────< product_variants ──< variant_attribute_options ──> attribute_options
   │  ▲              │  UNIQUE (product_id, combination_key)          (RESTRICT FK,
   │  │              │  UNIQUE (lower(sku)) WHERE sku IS NOT NULL     mirrors product_
   │  │ product_type_id (immutable)                                    attribute_values)
   │  └──────────────┘
   └──< product_categories >── categories        (Phase C; untouched by Variants)
categories ──< category_attribute_filters >── attributes   (Phase B; untouched)
```

Mode derivation: `Variable ⇔ EXISTS product_variants row for the product`.

---

## 3. Concurrency / locking protocol

### 3.1 Principles

1. **Single serialization resource per boundary:** the `products` row. Every
   operation that can read or change Simple/Variable state takes it
   `FOR UPDATE` first, then re-reads state and enforces invariants *inside* the
   transaction before writing. No check-then-write across transactions.
2. **Axis coordination serializes on the `product_types` row** (§4).
3. **Global lock order** (deadlock freedom): `product_types` row → `products`
   row → `product_variants` rows (optimistic `updated_at` check; see matrix).
   No operation acquires locks in any other order.
4. Catalog (Attribute) validation happens *before* transactions (read-only,
   outside locks — existing house pattern); everything it decides that others
   could invalidate is rechecked structurally inside the tx (axes, axis values,
   type status). Option active-ness is *not* rechecked in-tx: deactivating an
   option concurrently is indistinguishable from it having been deactivated
   just after creation — acceptable, same semantics as product attribute values
   today (stored values are historical; rendering uses the historical read).

### 3.2 Variant operations

**Create** (`ProductVariantRepository::insert`, one tx):
lock `product_types` row → lock `products` row → re-read inside tx: type status
must be Active (`ProductTypeNotActive`); recompute current axis set from
`product_type_attributes`; combination must cover **exactly** the current axes
(`VariantAxesChanged` on mismatch — client retries against fresh axes);
product must hold **no** Product-level values for axis attributes
(`ProductHasAxisValues`, D-A — checked on stored rows under the product lock);
insert variant + option rows. DB unique constraints map to
`DuplicateCombination` / `DuplicateSku` (§5). UC-level snapshot/catalog
pre-validation still runs first for precise, cheap errors; the in-tx rechecks
are authoritative.

**Delete** (one tx): lock `products` row → delete variant by `(product_id, id)`
(affected-rows check → `NotFound`); option rows cascade. Last-variant deletion
flips the product to Simple automatically (derived mode); no type-row lock
needed — deletions can never create the hazard §4 guards against (proof in §4.3).

**Update** (price/stock/sku only, D-B): optimistic-lock update on the Variant
row (`WHERE updated_at = loaded.updated_at`, house pattern). No product/type
lock: it touches neither the boundary nor axes. Races with delete resolve as
NotFound/Conflict; with create, disjoint rows.

### 3.3 Product operations (`ProductRepository::update`, one tx, existing wholesale rewrite)

Tx begins: `SELECT … FOR UPDATE` on the product row → optimistic `updated_at`
check (existing) → **I1**: if any Variant exists for the product and the new
aggregate's `price_minor`/`stock_quantity`/`currency` differ from the locked
row → `ProductIsVariable`. **I2**: if any Variant exists and the new aggregate
carries a value for any attribute in `variant_axis_ids` (passed by
SetProductAttributeValue from its snapshot; `&[]` from other callers) →
`ProductIsVariable`. Then existing value/image/category rewrites.

Consequences: price/stock/**currency** writes are rejected in Variable mode
(§7); axis-value writes are rejected in Variable mode; all other detail writes
(title, slug, categories, images, non-axis values, removals) proceed. Because
the check is inside the locked tx, the earlier race windows (price-write vs
first-create, axis-set vs first-create) are closed: both contenders serialize
on the product row, and the loser re-reads post-lock state.

`CreateProduct` is always Simple at birth (no lock needed; insert path
unchanged). `DeleteProduct` unchanged (row removal cascades; no boundary left
to protect).

### 3.4 Locking matrix

| Operation | product_types row | products row | Variant row | Invariants enforced inside tx |
|---|---|---|---|---|
| Create Variant | `FOR UPDATE` (1st) | `FOR UPDATE` (2nd) | insert | type Active; axes recomputed & exactly covered; no product axis values; combo/SKU unique (DB) |
| Delete Variant | — | `FOR UPDATE` | delete (+cascade) | variant belongs to product |
| Update Variant (price/stock/sku) | — | — | optimistic `updated_at` | row still exists / not concurrently changed |
| Product update (details / set / remove value) via `ProductRepository::update` | — | `FOR UPDATE` (1st) | — (EXISTS read) | I1 price/stock/currency lock; I2 axis-value lock; optimistic product check |
| Create Product | — | insert | — | (Simple at birth) |
| Delete Product | — | delete | cascade | — |
| Attach axis link (`is_variant_axis=true`) | `FOR UPDATE` | — | EXISTS recheck (port fast-path in UC) | no Variants for type (D-D) |
| Detach axis link | `FOR UPDATE` | — | EXISTS recheck (port fast-path in UC) | no Variants for type (D-D) |
| Attach/detach non-axis link | (existing flow) | — | — | unchanged semantics |
| ProductType archive/activate | (existing flow) | — | — | unchanged; blocks future Variant writes via in-tx type-status check |
| Category / category-filter ops | — | — | — | untouched, no new locks |

---

## 4. ProductType axis-change coordination (D-D)

### 4.1 Rule

Attach with `is_variant_axis=true` and detach of an axis link are rejected
(`422 PRODUCT_TYPE_HAS_VARIANTS`) while **any** product of the type has ≥1
Variant. Non-axis attach/detach and type archive/activate are unaffected.
There is no link-update endpoint, so these two operations enumerate all
axis-set changes.

### 4.2 Mechanism (two layers, one contract)

1. **Application contract (fast path):** Attach/Detach use cases call the
   ProductType-owned `ProductVariantCatalog::has_variants_for_product_type`
   port (adapter over Product's Variant repository — composition-boundary ACL,
   no direct cross-feature repository access) and fail fast with a precise
   error.
2. **Authoritative serialization (in-tx):** the repository operations for
   attach/detach run in a tx that first locks the `product_types` row
   `FOR UPDATE`, then — for axis-set-changing operations only — rechecks
   Variant existence with an `EXISTS` over `product_variants ⋈ products` for
   that type, then writes. The recheck is a persistence-level guard in the same
   class as Product's repo locking the `product_types` row (§3.2): the port
   call runs on a separate connection and cannot join the tx, so the locked
   recheck is what makes the check concurrency-safe; the port remains the
   application-layer contract and the source of the early, precise error.

### 4.3 Why this is race-free

Variant creation serializes on the **same** `product_types` row lock (taken
first, §3.2) and revalidates axes + type status inside the tx. Therefore, for
any create vs. axis-change pair, exactly one acquires the type lock first:

- Create first → its rows are committed (or the tx rolled back) before the
  axis-change recheck runs → recheck sees the Variants → axis change rejected.
- Axis-change first → create blocks, then re-reads the **new** axis set and
  type status inside its tx; a combination built against the old axes fails
  with `VariantAxesChanged` (422, retryable), never a silent mismatch.

Variant deletion taking no type lock is safe: deletions only shrink the
Variant set, so an axis-change recheck can at worst reject spuriously
(variant being deleted concurrently — safe direction) or legitimately proceed
once the last Variant is gone; any later create waits on the type lock and
validates against the new axes. Lock ordering (§3.1.3) is respected by every
path above, so no deadlock cycle exists.

---

## 5. Migration and schema

Single migration `2026-12-27-160000_create_product_variants` (up/down; no
backfill — feature-new tables; products data untouched):

- `product_variants(id PK, product_id FK→products ON DELETE CASCADE,
  sku VARCHAR(64) NULL, combination_key TEXT NOT NULL,
  price_minor BIGINT CHECK ≥ 0, stock_quantity BIGINT CHECK ≥ 0,
  created_at TIMESTAMPTZ NOT NULL, updated_at TIMESTAMPTZ NOT NULL,
  UNIQUE (product_id, combination_key))`
- `variant_attribute_options(variant_id FK→product_variants ON DELETE CASCADE,
  attribute_id, option_id,
  PK (variant_id, attribute_id),
  FK (attribute_id, option_id) → attribute_options (attribute_id, id)
     ON DELETE RESTRICT)` — same composite-FK pattern as
  `product_attribute_values`.
- Indexes: `product_variants(product_id)`;
  `variant_attribute_options(attribute_id)`, `(option_id)` (Phase E filtering);
  `CREATE UNIQUE INDEX uq_product_variants_sku_ci ON product_variants
  (lower(sku)) WHERE sku IS NOT NULL`.
- `src/schema.rs`: both tables + joinables + same-query allowance.

### 5.2 Canonical key

Options sorted by `attribute_id`; pairs `"<attribute_id>:<option_id>"`
(lowercase hyphenated UUIDs) joined by `";"`. Derived from the combination at
write time; immutable thereafter (D-B). Order-independent by construction.

### 5.3 SKU normalization policy (documented contract)

Pipeline at every entry point (domain constructor/mutator): **trim** →
empty/`null` ⇒ `None` → lowercase → length ≤ 64 (chars) else domain error.
Stored form is the normalized lowercase value; API responses echo the stored
(normalized) form. Uniqueness is case-insensitive by construction: the domain
normalizes before write *and* the DB enforces `UNIQUE (lower(sku))` — so
`"ABC-1"`, `" abc-1 "` collide as duplicates (`VARIANT_SKU_ALREADY_EXISTS`),
while any number of `None` SKUs coexist. Unicode case folding beyond ASCII
lowercasing is out of scope (codes are expected ASCII; `lower()` in Postgres
and Rust `to_lowercase` agree on ASCII).

---

## 6. How AttributeCatalog validates (unchanged contracts)

Combination builder (Product application layer, create-only per D-B):
(1) duplicate attribute in input → 422 `VARIANT_DUPLICATE_ATTRIBUTE`;
(2) attribute not an axis of the product's type → 422 `VARIANT_ATTRIBUTE_NOT_AXIS`;
(3) axis missing from input → 422 `VARIANT_COMBINATION_INCOMPLETE`;
(4) batch `validate_attribute_values` with `OptionValue` candidates →
Attribute owns: attribute exists/active, option belongs to it and is active.
Rejections map through the existing `ProductAttributeValueValidationError`
conversion. Rendering Variant options (responses) reuses the historical
`attribute_details` read — archived attributes/options still display,
consistent with product attribute rendering today.

---

## 7. Price / inventory ownership

- **Simple:** Product owns `price_minor`/`stock_quantity` (unchanged);
  `currency` likewise.
- **Variable:** each Variant owns price/stock; `currency` remains
  Product-owned and shared (D10) and is **write-locked** while Variants exist
  (changing it would silently re-denominate every Variant). Product
  price/stock/currency PATCHes → 422 `PRODUCT_IS_VARIABLE` (invariant I1, §3.3).
- Variant PATCH exposes only `sku`, `price_minor`, `stock_quantity` (D-B).
- Variable→Simple (last Variant deleted): Product price/stock/currency are
  whatever the product row holds (untouched while Variable); **no inventory
  transfer** in either direction (approved). Axis values become settable again.

---

## 8. API changes

New endpoints (all under the existing admin-key auth):

| Method & path | Purpose |
|---|---|
| `POST /products/{id}/variants` | Create (body: `options[{attribute_id, option_id}]`, `sku?`, `price_minor`, `stock_quantity`) → 201 |
| `GET /products/{id}/variants` | List → 200 |
| `GET /products/{id}/variants/{variant_id}` | Detail → 200 |
| `PATCH /products/{id}/variants/{variant_id}` | `sku?`/`price_minor`/`stock_quantity` only (D-B) → 200 |
| `DELETE /products/{id}/variants/{variant_id}` | → 204 |

`ProductResponse`/`ProductDetails` gain `mode: "simple" | "variable"` (derived)
and embedded `variants` (batch-loaded in lists; one extra query per page —
same pattern as attribute values). Variant response embeds resolved option
display details (code, titles) via the historical catalog read; `combination_key`
is **not** exposed (internal identity).

New/changed error contract (D-E — dedicated codes):

| Code | Status | When |
|---|---|---|
| `VARIANT_NOT_FOUND` | 404 | variant missing or belongs to another product |
| `VARIANT_DUPLICATE_ATTRIBUTE` | 422 | same attribute twice in create input |
| `VARIANT_ATTRIBUTE_NOT_AXIS` | 422 | input attribute is not a configured axis |
| `VARIANT_COMBINATION_INCOMPLETE` | 422 | an axis has no selected option |
| `PRODUCT_TYPE_HAS_NO_VARIANT_AXES` | 422 | type defines zero axes |
| `PRODUCT_HAS_AXIS_VALUES` | 422 | first-create while product-level axis values exist (D-A) |
| `PRODUCT_IS_VARIABLE` | 422 | price/stock/currency write or axis-value write while Variants exist (I1/I2) |
| `PRODUCT_TYPE_HAS_VARIANTS` | 422 | axis attach/detach while Variants exist (D-D) |
| `VARIANT_AXES_CHANGED` | 422 | axes changed between UC validation and locked tx (retryable) |
| `VARIANT_COMBINATION_ALREADY_EXISTS` | 409 | duplicate canonical combination |
| `VARIANT_SKU_ALREADY_EXISTS` | 409 | duplicate normalized SKU |
| `VARIANT_CONCURRENTLY_MODIFIED` | 409 | optimistic-lock race on Variant update |

Reused unchanged: `PRODUCT_NOT_FOUND`, `PRODUCT_TYPE_NOT_FOUND`,
`PRODUCT_TYPE_NOT_ACTIVE`, `ATTRIBUTE_NOT_FOUND`, `ATTRIBUTE_NOT_ACTIVE`,
`ATTRIBUTE_OPTION_NOT_FOUND`, `ATTRIBUTE_OPTION_NOT_ACTIVE`,
`PRODUCT_CONCURRENTLY_MODIFIED`.

Breaking changes vs. today: (a) axis attribute values can no longer be *set*
once a product is Variable (422); (b) product price/stock/currency can no
longer be *changed* while Variable (422). Both are the approved D-decisions;
everything else is additive. README documents all of it.

---

## 9. Revised integration-test plan

**Unit**
- Canonical key: permutations of the same combination → identical key; distinct
  combinations → distinct keys.
- Combination builder: duplicate attribute, non-axis attribute, incomplete
  combination, no-axes type; catalog rejections pass through (option of wrong
  attribute, inactive option, inactive attribute) via mocks.
- SKU normalization: trim/case/empty→None/>64 rejection; `" ABC "` ≡ `"abc"`.
- Variant domain: price/stock bounds; combination structural rules.
- Locks (mock-based): UpdateProductDetails on Variable product → 422 before
  repo write (fast path where applicable); SetProductAttributeValue axis on
  Variable → 422.
- Axis guard: Attach(axis)/Detach(axis link) with `has_variants=true` port →
  422 and no repo write; non-axis attach/detach unaffected.

**Integration (DB)**
- CRUD roundtrip: create → fetch (combination + key persisted) → PATCH
  price/stock/sku → delete; options cascade on Variant delete; Variants +
  options cascade on Product delete.
- Duplicate combination (including **shuffled input order**) → 409; duplicate
  normalized SKU (`"ABC-1"` vs `" abc-1 "`) → 409; multiple `None` SKUs coexist.
- D-A: product with axis value → first create 422 `PRODUCT_HAS_AXIS_VALUES`;
  after removing the value → create succeeds.
- Variable locks: PATCH price/stock/currency → 422; set axis value → 422;
  set non-axis value still works; remove value still works; other detail
  PATCHes still work.
- Last-variant deletion → mode Simple again: price PATCH works; axis value
  settable.
- D-D sequential: with Variants present, attach-new-axis → 422, detach-axis → 422,
  attach/detach non-axis → OK; delete all Variants → axis ops allowed again.
- Composite FK: raw insert of an option belonging to a different attribute →
  DB rejection.
- ProductDetails embedding: `mode` flips correctly; list embeds variants.

**Concurrency (new)**
- Parallel creates, same combination (shuffled inputs): exactly one succeeds,
  other gets 409. Parallel creates, different combinations: both succeed.
- Parallel creates, same normalized SKU (different combinations): exactly one 409.
- Create-Variant ∥ axis-attach: final state is one of the two legal serial
  outcomes — (variant exists under old axes ∧ attach 422) or (attach committed
  ∧ variant either 422 `VARIANT_AXES_CHANGED`/incomplete under new axes or
  complete under the new axes). Assert: never (variant exists ∧ incomplete
  under final axes).
- Set-axis-value ∥ first-Variant-create: assert NOT (axis value stored ∧
  Variants exist) afterwards — exactly the loser's error surfaces (422 either
  `PRODUCT_HAS_AXIS_VALUES` or `PRODUCT_IS_VARIABLE`).
- Price-PATCH ∥ first-Variant-create: assert serialization outcome — if the
  PATCH succeeded it linearized before the create (price write then Variable);
  if create won, PATCH gets 422 `PRODUCT_IS_VARIABLE`. Assert final state
  matches one of the two legal serializations (no torn write).
- Last-Variant-delete ∥ price-PATCH: symmetric — PATCH either 422 (delete
  linearized after) or succeeds (delete linearized before); final mode/price
  consistent with the winning order as observed by the responses.

All concurrency tests use `tokio::join!` over independent pooled connections
against the real test DB (unique/lock behavior is DB-level; mocks cannot prove it).

## 10. Implementation sequence (upon approval)

1. Pre-step micro-change: remove Phase C `created_at` staggering (+ test
   assertion adjustments to set comparisons); its own commit, CI green.
2. Migration + `schema.rs`.
3. Domain: `ProductVariant` aggregate; `ProductDetails` gains `mode`/`variants`.
4. Ports: `ProductVariantRepository` (+ impl with §3 locks), `ProductRepository::update`
   signature + I1/I2, ProductType `ProductVariantCatalog` port + adapter, state wiring.
5. Application: combination builder, 5 Variant use cases, lock integration in
   Update/Set use cases (fast paths), axis-guard in Attach/Detach.
6. HTTP: variant requests/responses/handlers/routes/error mapping; product
   response fields.
7. Tests per §9; fixtures extended locally in test files.
8. README (variants section, SKU policy, breaking changes).
9. Temp-CI verification cycles → plain-CI closeout → report. **Phase D only;
   Phase E (variant filtering queries) untouched** — indexes are laid down now,
   query API later.

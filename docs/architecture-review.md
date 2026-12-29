# Architecture Review & Redesign — Category, Attribute, ProductType, Product, ProductVariant

**Status:** PROPOSAL — awaiting approval. No implementation until reviewed.
**Date:** 2026-12-25
**Scope:** relationships and responsibilities among the five commerce domains in the
Rust modular monolith (feature-based, hexagonal: domain / application / infrastructure /
presentation, with `src/integrations/*` adapters between consumers and providers).

> Guiding principle: correct domain ownership and data integrity first; files and
> struct names second. Where a stated requirement conflicts with the current code,
> the code evidence is cited and the conflict is treated as a finding, not papered over.

---

## Executive summary

The current codebase is structurally sound: clean hexagonal layering, one-way ports
with adapters in `integrations/`, no cross-feature repository access, batched read
models (no N+1 in attribute details), optimistic locking on Product and Category,
advisory locking on category moves, and unusually thorough attribute-value validation.

The problems are **semantic**, not structural:

1. Category storefront filters are currently **derived from ProductType** (shipped
   in the previous task) — this violates the requirement that a Category explicitly
   owns its filter configuration (P-01).
2. The ProductType↔Attribute junction cannot express **required** attributes or
   **variant axes** (P-02).
3. Products belong to **at most one** category (single nullable FK), contradicting
   the multi-category requirement (P-04).
4. **ProductVariant does not exist** — there is no sellable-configuration identity,
   and price/stock can only live on Product today (P-05).
5. MultiSelect is half-supported end-to-end and structurally blocked at persistence
   (P-03).
6. Read contracts built for historical product display (any-status attributes,
   inactive options) are being reused for storefront filtering (P-08).

The target architecture keeps the existing skeleton and fixes ownership:
explicit category filter configuration, an enriched type↔attribute junction,
category membership as a junction, a new `product_variant` feature with a
canonical combination identity, and variant-aware filtering semantics
(all variant conditions must match the **same** variant).

---

## Stage 1 — Current implementation (as inspected)

Evidence sources: `src/schema.rs`, all migrations in `migrations/`, domain aggregates,
application ports/use cases, `src/integrations/*` adapters, and HTTP routes.

### 1.1 Attribute

- Aggregate `Attribute` **owns its options** (`add_option`, `update_option`,
  `activate_option`, `deactivate_option`, `reorder_options` are aggregate methods).
- Lifecycle `Draft → Active → Archived` (`AttributeStatus`). Activation rules:
  draft-only, **MultiSelect cannot be activated**, Select/MultiSelect require ≥1
  active option. Archiving has **no usage guard**.
- Data types: `Text | Number | Boolean | Select | MultiSelect`
  (`supports_options`, `is_multiple`, `supports_unit` helpers exist).
- Options: `code`, bilingual titles, `sort_order`, `is_active` bool. **No timestamps**,
  no per-option lifecycle enum. There is no delete-option or delete-attribute use case
  (deactivate/archive only).
- Read side: `AttributeReadRepository::find_details_by_ids` returns attributes of
  **any status** with **all options including inactive ones** (flagged via `is_active`),
  batched in two queries. A validation snapshot
  (`AttributeValidationSnapshot` with status + option active flags) backs the
  product-facing validator.

### 1.2 ProductType

- Aggregate `ProductType` with the same `Draft → Active → Archived` lifecycle;
  attributes are **not** part of the aggregate — links live in the junction table
  `product_type_attributes(product_type_id, attribute_id, created_at)` manipulated by
  `attach_attribute_to_product_type` / `detach_attribute_from_product_type`.
  Attach rules: type must not be Archived (Draft allowed), attribute must exist
  (**any status** — `attribute_exists` is status-agnostic). Junction FKs are
  `ON DELETE CASCADE` on both sides.
- **The junction has no `is_required`, no `is_variant_axis`, no ordering.**
- Read side: `ProductTypeReadRepository::find_snapshot` returns
  `{ status, attribute_ids }` — flat ID list, no per-link semantics.
- No hard delete (archive only).

### 1.3 Product

- Aggregate `Product`: `category_id: Option<CategoryId>` (**single, nullable**),
  immutable `product_type_id` (required, FK `ON DELETE RESTRICT`), `price_minor`,
  `currency`, `stock_quantity` on the product itself, `images`, `attribute_values`.
  **No status/lifecycle**; hard delete only.
- `ProductAttributeValue`: exactly one of `option_id` xor free-form `value`;
  at most one value per attribute (aggregate-enforced, and DB-enforced by composite
  PK `(product_id, attribute_id)`). Free-form values (text/number/boolean) are stored
  as **TEXT**; numbers are parsed/normalized by the application validator at write time.
- Validation on create/set-value is thorough and layered:
  type exists → type **Active** → attribute ∈ type links → attribute **Active** →
  option belongs & is **Active** → type-specific value shape (incl. MultiSelect and
  option-required rejections). Product depends on Attribute/ProductType only through
  consumer-owned ports (`AttributeCatalog`, `ProductTypeCatalog`) with adapters in
  `integrations/product_attribute` and `integrations/product_product_type`.
- Persistence: optimistic locking via `updated_at`; list query filters by
  `category_id = ?` and case-insensitive title/slug search only.
- DB integrity is strong: composite FK `(attribute_id, option_id)` guarantees an
  option belongs to its attribute; attribute/option FKs are `ON DELETE RESTRICT`;
  `CHECK ((option_id IS NULL) <> (value IS NULL))`.
- MultiSelect is structurally impossible today: single `option_id` column + composite
  PK, DB `CHECK (data_type <> 'multi_select' OR status <> 'active')`, domain
  `MultiSelectNotSupported` on activation — the migration comment states this openly.

### 1.4 Category

- Tree aggregate with parent/self/cycle guards, sort, optimistic locking, advisory
  lock for move operations, children-guarded delete.
- `categories.product_type_id` (nullable FK, `ON DELETE SET NULL`) was added in the
  previous task, **informational only**; validated on create/update via a
  category-owned `ProductTypeCatalog` port.
- `GET /categories/{id}/attributes` (previous task) **derives** filter attributes
  from the category's product type links. Category tree responses do **not** include
  `product_type_id` (tree query doesn't select it) while detail responses do.

### 1.5 ProductVariant

- **Does not exist.** No table, aggregate, port, use case, route, or test mentions
  variants (grep verified). Price and stock exist only on `products`.

### 1.6 Cross-cutting patterns worth keeping

| Pattern | Evidence |
|---|---|
| Consumer-owned outbound ports + adapters in `integrations/` | `product_attribute`, `product_product_type`, `product_type_attribute`, `category_product_type` |
| Batched read repositories (no N+1) | `find_details_by_ids`, `find_snapshot` |
| Optimistic locking | Product & Category `updated_at` filters |
| DB-level referential guarantees | composite FK option↔attribute; CHECK xor; RESTRICT on structural FKs |
| Advisory lock for hierarchy moves | `advisory_lock_row`, category move path |
| Archive-over-delete for Attribute/ProductType | status lifecycles, no delete use cases |

---

## Stage 2 — Problems

Severity: **H**igh = blocks a stated requirement or risks data integrity;
**M**edium = inconsistency/coupling that will compound; **L**ow = cosmetic/minor.

### P-01 (H) Category filters are inherited from ProductType — wrong owner
`GetCategoryAttributes` resolves filters as "attributes linked to the category's
product type." Consequences: attaching an attribute to a type silently changes the
storefront filters of **every** category using that type; two categories sharing a
type cannot have different filters; filter ordering follows attribute code, not
merchandising intent. Requirement §3 demands explicit, per-category filter ownership.
*This is a design conflict introduced by the previous task's Phase 1 and must be
corrected — see D1.*

### P-02 (H) Junction cannot express required attributes or variant axes
`product_type_attributes` is a bare M2M. There is no way to say "Color is required
for Smartphones" or "Color and Storage are the variant axes for Smartphones."
Requirements §1 (required/optional), §1/§6 (variant-eligible attributes) are
inexpressible today.

### P-03 (M) MultiSelect is a half-finished vertical slice
Domain enum, validator branch, DB CHECK, and activation guard all exist — because
persistence cannot store it (single `option_id`, PK `(product_id, attribute_id)`).
Three layers disagree about whether the feature exists. Either it must be properly
supported (value rows per option) or explicitly deferred as unsupported everywhere.
It does **not** block variants (axes are Select-only by definition).

### P-04 (H) Products have at most one category; membership is a nullable FK
Requirement §2/§4: a product may belong to **multiple** categories. Today:
`products.category_id` single nullable FK. Side effects: category filtering is
exact-single-match; deleting a category `SET NULL`s products (they silently vanish
from navigation-scoped queries); no primary-category or ordering concept.

### P-05 (H) No ProductVariant — variable products are unmodelable
Requirement §5/§6: distinct sellable configurations with their own price/stock and
option-combination identity. Today price/stock live only on `products`, so a
"Smartphone Black/256" and "Smartphone White/256" cannot be priced or stocked
independently, and there is no identity to deduplicate combinations.

### P-06 (M) No required-attribute completeness validation
Even if P-02 is fixed, nothing defines **when** required attributes must be present.
Products have no draft state, so "required" enforcement timing is a real decision
(see D9). Related: detaching an attribute from a type leaves existing product values
in place (values FK to Attribute, not to the type link) — acceptable, but currently
undocumented behavior.

### P-07 (M) Lifecycle changes ignore usage
- Archiving an Attribute, deactivating an Option, or detaching a type link does not
  check whether products (or future variants) use it. Hard deletes are RESTRICT-protected,
  and validators block **new** values on inactive data — good — but deactivating an
  option already referenced by a sellable variant would silently corrupt that variant.
- `attach_attribute` accepts Draft **and Archived** attributes (existence-only check).
  Draft-attach is defensible (schema-first authoring); Archived-attach is not.

### P-08 (M) One read contract serves two audiences with opposite needs
`find_details_by_ids` deliberately returns any-status attributes and inactive options
— correct for rendering **historical product values**. The category filter endpoint
reuses an equivalent path, so storefront filters can advertise draft attributes and
inactive options. Storefront filter definitions need their own contract:
**Active attribute + active options only**, ordered by category filter configuration.

### P-09 (L) Category API inconsistency
Detail responses include `product_type_id`; tree responses cannot (query doesn't
select it). Minor, but it will confuse API consumers once filters become explicit.

### P-10 (M) Number/Boolean values stored as TEXT
Equality filtering works; **range filtering and numeric ordering do not** (lexicographic
comparison: `"10" < "2"`). Any future price-like attribute filters (weight, capacity)
need either a typed numeric column or a maintained cast/index strategy. Decide before
Phase E scope is frozen (equality-only v1 is acceptable if stated).

### P-11 (H, forward-looking) Duplicate variant combinations cannot be DB-enforced naively
A variant's identity is a **set** of (attribute, option) pairs spread across rows;
no plain UNIQUE constraint on the child table expresses "no two variants of this
product have the same combination." Application-only checks race under concurrency.
The codebase already demonstrates the right instinct elsewhere (optimistic locking,
advisory locks) — variant creation needs a DB-level backstop (canonical combination
key, §3.5).

### P-12 (H, forward-looking) No attribute/variant-aware product filtering exists
`list_products` filters by single `category_id` + search only. Requirement §7 needs:
AND across attributes, OR within an attribute, **same-variant matching** for variant
attributes (never stitch Black from variant A with 256GB from variant B), no duplicate
products. Done naively in the application layer this becomes N+1; it must be one
expressive read query (§3.10).

### P-13 (L) Product has no lifecycle status
No Draft/Archived for products, hard delete only. Noted for completeness; **no
requirement asks for it** — out of scope unless you say otherwise (variants *do* need
an active flag, §3.5).

---

## Stage 3 — Target architecture

### 3.1 Domain ownership

| Domain | Owns | Explicitly does not own |
|---|---|---|
| **Attribute** | Characteristic definitions, data types, options, option activation, attribute lifecycle | Which types may use it; which categories filter by it; variant eligibility |
| **ProductType** | Per-type link semantics: which attributes are allowed, which are **required**, which are **variant axes** | Attribute definitions/options; category relationships; product values |
| **Category** | Hierarchy; optional informational `product_type_id`; **explicit filter configuration** (which attributes, in which order) | ProductType rules; product membership enforcement; attribute definitions |
| **Product** | Sellable item: exactly one ProductType, category memberships, product-level characteristics, images; price/stock **in simple mode**; mode guard (§3.6) | Attribute/Type definitions; variant configurations; category filter config |
| **ProductVariant** | Sellable configurations of a product: option combination (axes), own price/stock/SKU, active flag | Product-level characteristics; attribute definitions; the set of axes (ProductType decides) |

Dependency direction (via consumer-owned ports + adapters, as today — no cycles):

```
Product ──► ProductType (snapshot: status, links+flags)      Product ──► Attribute (validate/details)
Product ──► ProductVariant read (has-variants guard, §3.6)   ProductVariant ──► Product (exists + type snapshot)
ProductVariant ──► Attribute (validate axis options)         Category ──► Attribute (filter definitions read)
Category ──► ProductType (existence only — informational link + filter seeding)
```

No feature touches another's repository or calls another's use cases; all
composition happens through the consumer's own port, implemented by an adapter
over the provider's **read** repository/validator service (existing pattern).

### 3.2 Relationship diagram

```mermaid
erDiagram
    CATEGORIES ||--o{ CATEGORIES : "parent_id hierarchy"
    PRODUCT_TYPES ||--o{ CATEGORIES : "product_type_id nullable, informational, SET NULL"
    PRODUCT_TYPES ||--o{ PRODUCT_TYPE_ATTRIBUTES : "owns links"
    ATTRIBUTES ||--o{ PRODUCT_TYPE_ATTRIBUTES : "linked with is_required / is_variant_axis"
    ATTRIBUTES ||--o{ ATTRIBUTE_OPTIONS : "owns options (is_active)"
    CATEGORIES ||--o{ CATEGORY_ATTRIBUTE_FILTERS : "explicit filter config + sort_order"
    ATTRIBUTES ||--o{ CATEGORY_ATTRIBUTE_FILTERS : "filterable in category"
    PRODUCTS }o--|| PRODUCT_TYPES : "exactly one type, RESTRICT"
    PRODUCTS ||--o{ PRODUCT_CATEGORIES : "memberships (replaces category_id FK)"
    CATEGORIES ||--o{ PRODUCT_CATEGORIES : "memberships"
    PRODUCTS ||--o{ PRODUCT_ATTRIBUTE_VALUES : "product-level characteristics"
    ATTRIBUTES ||--o{ PRODUCT_ATTRIBUTE_VALUES : "describes value"
    ATTRIBUTE_OPTIONS ||--o{ PRODUCT_ATTRIBUTE_VALUES : "selected option, composite FK, RESTRICT"
    PRODUCTS ||--o{ PRODUCT_VARIANTS : "0..n variants; >0 => variable mode"
    PRODUCT_VARIANTS ||--o{ VARIANT_ATTRIBUTE_OPTIONS : "one option per axis attribute"
    ATTRIBUTES ||--o{ VARIANT_ATTRIBUTE_OPTIONS : "axis attribute, composite FK"
    ATTRIBUTE_OPTIONS ||--o{ VARIANT_ATTRIBUTE_OPTIONS : "selected option, composite FK, RESTRICT"
```

New/changed structures are marked **(new)** in §3.3–3.7.

### 3.3 ProductType ↔ Attribute (enriched junction) — solves P-02, P-06

`product_type_attributes` gains:
- `is_required BOOLEAN NOT NULL DEFAULT false`
- `is_variant_axis BOOLEAN NOT NULL DEFAULT false`

Semantics:
- **Required**: enforcing at product create (all required attributes of the type must
  have values) and forbidding removal of a required attribute's value afterwards.
  Product has no draft state to relax this (D9 if you prefer a softer rule).
- **Variant axis**: attribute is eligible to distinguish variants *for this type*.
  Eligibility is per-type, not global on Attribute — the same attribute (Color) can be
  an axis for Smartphones and a plain characteristic for TVs. Axis attributes must be
  `Select` type — enforceable only at application level (cross-table fact); variant
  validation re-checks against the Active attribute via the Attribute port anyway.
- Attach/detach API gains optional flags (additive, non-breaking). Attach of an
  **Archived** attribute is rejected; Draft remains attachable (schema-first), and the
  ProductType snapshot exposes flags so Product/Variant validation is one batched read.
- `ProductTypeSnapshot.attribute_ids: Vec<AttributeId>` becomes
  `attributes: Vec<ProductTypeAttributeLink { attribute_id, is_required, is_variant_axis }>`
  — internal contract change, adapters updated in the same phase.

### 3.4 Category ↔ filters (explicit ownership) — solves P-01, P-08, P-09

New table **(new)** `category_attribute_filters`:
`(category_id, attribute_id, sort_order)`, PK `(category_id, attribute_id)`,
`UNIQUE (category_id, sort_order)`, FKs: category `CASCADE` (config dies with the
category), attribute `RESTRICT` (attributes are archived, not deleted, in practice).

- Admin endpoints to manage a category's filter list and ordering (add/remove/reorder,
  or a single replace-set operation — implementation detail for Phase B).
- `GET /categories/{id}/attributes` is **redefined**: it returns the category's
  *configured* filters, each resolved through a storefront read contract —
  Active attributes only, active options only, ordered by `sort_order`, options by
  their own `sort_order`. Inactive options are excluded (fixes P-08 without changing
  the historical-details contract used by product rendering).
- `categories.product_type_id` **stays, informational only** (requirement §2). Its role
  shrinks to grouping/defaults: e.g., an admin convenience operation "seed filters
  from the category's product type" copies current links into explicit filter rows
  once — after that, the two evolve independently. No automatic inheritance.
- Tree responses gain `product_type_id` for consistency (P-09) — one column added
  to the tree query.

### 3.5 ProductVariant (new feature) — solves P-05, P-11

New feature `product_variant`, mirroring the existing feature layout.

Tables **(new)**:

```sql
product_variants (
  id UUID PK,
  product_id UUID FK -> products ON DELETE CASCADE,   -- variant is owned by product
  sku VARCHAR(100) NULL,                               -- partial-unique (D8)
  price_minor BIGINT NOT NULL CHECK (price_minor >= 0),
  currency VARCHAR(3) NOT NULL CHECK (currency ~ '^[A-Z]{3}$'),
  stock_quantity BIGINT NOT NULL CHECK (stock_quantity >= 0),
  is_active BOOLEAN NOT NULL DEFAULT true,
  combination_key TEXT NOT NULL,                       -- canonical identity, §below
  created_at, updated_at,
  UNIQUE (product_id, combination_key),
  CHECK (created_at <= updated_at)
)
CREATE UNIQUE INDEX uq_product_variants_sku ON product_variants(sku) WHERE sku IS NOT NULL;

variant_attribute_options (
  variant_id UUID FK -> product_variants ON DELETE CASCADE,
  attribute_id UUID NOT NULL,
  option_id UUID NOT NULL,
  PRIMARY KEY (variant_id, attribute_id),              -- ≤1 option per attribute per variant
  FK (attribute_id, option_id) -> attribute_options(attribute_id, id) ON DELETE RESTRICT
)
```

**Identity.** A variant is the *full* combination of axis selections (D3):
every variant-axis attribute of the product's type appears exactly once.
`combination_key` = canonical string of pairs sorted by attribute_id
(e.g. `attrUuid=optUuid;attrUuid=optUuid`), computed at write time from the
validated selections. `UNIQUE(product_id, combination_key)` makes duplicate
combinations impossible **under concurrency** — the DB is the backstop, the
application check only produces a friendly error (P-11). Attribute input ordering
cannot affect identity because the key is sorted by construction.

**Command validation** (application, via ports — never Attribute internals):
product exists; product's type is Active; every submitted attribute is a variant
axis of that type; all axes are present (D3); each option exists, belongs to its
attribute (also DB-guaranteed), and is **active**; attribute is **Active** and
Select-typed. Reuse the existing validator shape (`validate_attribute_value`
pattern) through variant's own `AttributeCatalog` port.

**Lifecycle guards** (P-07): deactivating an option or archiving an attribute that
is referenced by any variant is rejected by Attribute-side usage checks **or** —
preferred, keeping Attribute independent — variants referencing inactive
options/attributes are treated as not sellable in read models, and variant
*reactivation* re-validates option/attribute activeness. Recommend the latter
(reactivation check) plus an explicit Attribute-side guard option in D-list;
decide in Phase D. Variant updates that change combination are treated as
delete+create semantics via the same uniqueness backstop.

### 3.6 Simple ↔ Variable coexistence — solves P-05 ambiguity

**Mode is derived, not stored:** a product is in *variable mode* iff at least one
`product_variants` row exists for it (regardless of `is_active`).

- **Simple mode** (no variant rows): product-level `price_minor`/`stock_quantity`
  are the sellable truth; product-level attribute values may include axis attributes
  as ordinary characteristics (a simple black phone).
- **Variable mode** (≥1 variant row): each **active** variant's price/stock is the
  sellable truth for that configuration. Product-level price/stock are **locked**:
  price/stock change operations on the product are rejected while variants exist
  (D4 — recommended over silently ignoring). Values are retained untouched, so
  deleting all variants returns the product to simple mode with its previous
  price/stock — no data migration on transition either way.
- If all variants are deactivated, the product has no sellable configuration —
  correct semantics (seller disabled everything), **not** a silent fallback to
  product-level price.
- Creating the first variant does **not** move stock/price automatically; variant
  price/stock are set explicitly at creation (currency defaults from the product).
  No silent quantity migration — explicit seller action only.
- Guard implementation: Product's price/stock use cases consult a consumer-owned
  `VariantPresence` port (adapter over variant read repository) — one-way,
  acyclic at the feature level (§3.1 diagram); variant feature consults Product
  via its own catalog port. No use-case-to-use-case calls.

### 3.7 Product ↔ Category membership — solves P-04

New table **(new)** `product_categories(product_id, category_id)` PK both;
FK product `CASCADE`, FK category `CASCADE` (membership rows die with either side;
the product itself survives category deletion, unlike today's `SET NULL` on the
product row — effect is equivalent, modeling is honest).

- `products.category_id` is dropped after data migration (backfill rows where not null).
- Product aggregate holds `category_ids` (ordered set); create/update set memberships
  (existence-validated through a Category catalog port — product already validates
  category existence today via repository error mapping; keep that contract).
- Responses: `category_id` → `category_ids: [...]` — **breaking API change** (Stage 4).
- List filtering `?category_id=` keeps its name; semantics become "member of"
  (direct only v1; subtree-inclusive mode is a possible later opt-in — D6).

### 3.8 Read-side composition & filtering — solves P-12, enables facets

All storefront reads stay single-purpose ports over read repositories; no feature
calls another's use cases; no N+1 (batch loads, EXISTS subqueries).

**Filter definitions** (`GET /categories/{id}/attributes`): explicit config (§3.4) →
batched Active-only details read → ordered response. This is the v1 API the
requirement asks for (definitions + available active options).

**Product filtering** (`GET /products` extension — Phase E):
request form: repeated per-attribute option sets, e.g.
`?category_id=…&attributes[attrId]=opt1,opt2&attributes[otherAttrId]=opt3`
(exact encoding is a Phase E detail; semantics are contractual):

- **OR within** an attribute: `option_id IN (…)`.
- **AND across** attributes.
- **Product-level attributes**: `EXISTS` a matching `product_attribute_values` row.
- **Variant-axis attributes**: a single `EXISTS` over `product_variants` JOIN
  `variant_attribute_options` restricted to **active** variants, requiring **all**
  axis conditions to match rows of the *same* variant
  (`GROUP BY variant_id HAVING COUNT(DISTINCT attribute_id) = N`). Cross-variant
  stitching is therefore impossible by construction.
- **Axis attributes in simple mode**: match product-level values when the product
  has no variants (D5) — i.e. axis condition =
  `(same-variant match) OR (no variants AND product-level match)`.
- `EXISTS` (not JOIN) ⇒ no duplicate products when several variants match;
  pagination counts stay correct.
- Category scoping via `product_categories` membership (EXISTS), same query.

**Dynamic facets** (Phase F, no redesign needed later): for a category (and current
selected filters), per configured filter attribute, count **distinct products** per
active option: product-level attributes count from `product_attribute_values`;
axis attributes count distinct products having an active variant with that option.
Facet counts are computed in the product read repository with aggregation queries;
the category feature only orchestrates config + definitions. Cross-filter refinement
(counts respecting *other* selections) is a query-shape choice within this design,
not a new architecture.

### 3.9 Integrity matrix

| Invariant | Domain | Application | Database | Tx / Lock |
|---|---|---|---|---|
| Option belongs to its attribute | — | validator | **composite FK** (existing) | — |
| ≤1 value per (product, attribute) | aggregate set semantics | validator | **composite PK** (existing) | — |
| Product's type Active; attribute ∈ type links | — | snapshot check (existing) | FK RESTRICT (existing) | — |
| Required attributes present; not removable | — | snapshot flags check (P-02 fix) | — (cross-row fact) | product optimistic lock (existing) |
| Axis attributes are Select & Active | — | validator + snapshot flags | — (cross-table) | — |
| Variant = full axis combination, 1 option/axis | aggregate ctor | variant validation | **PK (variant, attribute)** | — |
| No duplicate combination per product | — | friendly pre-check | **UNIQUE (product_id, combination_key)** | unique-index backstop under concurrency |
| SKU unique if present | — | — | **partial unique index** | — |
| Price/stock ownership (simple vs variable) | — | product guard via presence port (D4) | CHECK ≥ 0 (existing pattern) | product optimistic lock |
| Option/attribute not deleted while referenced | — | archive/deactivate guards (P-07) | **FK RESTRICT** (existing) | — |
| Category filter ordering unique per category | — | reorder op | **UNIQUE (category_id, sort_order)** | — |
| Category hierarchy acyclic | aggregate + builder (existing) | move checks | CHECKs (existing) | **advisory lock** (existing) |

Rule of thumb applied throughout: the database enforces anything expressible
declaratively; the application enforces cross-aggregate facts (type activeness,
axis eligibility) via snapshots; the domain enforces intra-aggregate invariants.

### 3.10 API responsibilities (target, deltas only)

| Endpoint | Change |
|---|---|
| `POST /product-types/{id}/attributes` | gains optional `is_required`, `is_variant_axis` |
| `GET /product-types/{id}/attributes` | exposes the two flags per link |
| `GET /categories/{id}/attributes` | **redefined**: explicit config, Active-only, config-ordered |
| `POST/DELETE/PATCH /categories/{id}/attributes…` | **new**: manage explicit filter config (+ optional seed-from-type) |
| `POST /products`, `PATCH /products/{id}` | `category_id` → `category_ids[]`; required-completeness validation now applies |
| `GET /products/{id}` | `category_ids[]` in response |
| `GET /products` | `?category_id=` semantics via membership; **new** attribute filters (Phase E) |
| `POST /products/{id}/variants`, `GET …/variants`, `PATCH/DELETE …/variants/{variantId}` | **new** variant CRUD (Phase D) |
| `GET /categories/{id}/facets` | **new** dynamic facets (Phase F) |

---

## Stage 4 — Current vs target

### Keep (already correct — do not touch)
Hexagonal layering and consumer-port discipline; Attribute aggregate owning options;
validator depth (exist/active/option-active checks); composite FK option↔attribute;
optimistic locking; category advisory-lock moves; archive-over-delete lifecycles;
batched read repositories; RESTRICT-first structural FK policies.

### Change
- `product_type_attributes`: add `is_required`, `is_variant_axis` (§3.3).
- `ProductTypeSnapshot`: flat IDs → links with flags (internal contract).
- `GET /categories/{id}/attributes`: type-derived → explicit-config, Active-only (§3.4).
- Products: `category_id` FK → `product_categories` membership (§3.7).
- Product price/stock writes: guarded while variants exist (§3.6, D4).
- Attach use case: reject Archived attributes (P-07).
- Category tree query: select `product_type_id` (P-09).

### Remove
- Derivation of category filters from ProductType (P-01) — replaced by explicit config.
- `products.category_id` column — after backfill (Phase C).
- The now-misleading reuse of historical details contract for storefront filters (P-08)
  — product display keeps its contract; storefront gets its own.

### Introduce
- `category_attribute_filters` table + admin endpoints.
- `product_categories` table.
- `product_variants` + `variant_attribute_options` tables; new `product_variant` feature.
- `combination_key` identity + partial-unique SKU index.
- Attribute filtering parameters on `GET /products` (EXISTS-based, same-variant safe).
- Facets read model/endpoint (Phase F).
- Storefront attribute-definitions read contract (Active-only).

### Migrations required
| # | Migration | Phase |
|---|---|---|
| M1 | `product_type_attributes` += `is_required`, `is_variant_axis` (defaults false) | A |
| M2 | `category_attribute_filters` create (+ backfill option: seed from current type links, one-time) | B |
| M3 | `product_categories` create + backfill from `products.category_id`; drop column | C |
| M4 | `product_variants`, `variant_attribute_options` create + indexes | D |
| M5 | Filter indexes: `(attribute_id, option_id)` on values/options-of-variant | E |
| M6 | (only if approved) MultiSelect storage redesign | G |

### Breaking API changes (flagged deliberately)
1. `GET /categories/{id}/attributes` semantics change (P-01 fix) — clients relying on
   type-inheritance must migrate to explicit config (Phase B includes the one-time
   backfill so current behavior is preserved as data, then evolves independently).
2. Product payloads: `category_id` → `category_ids[]` (Phase C).
3. Product creation may now reject payloads missing required attributes (Phase A, D9).
4. Product price/stock PATCH rejected while variants exist (Phase D, D4).

---

## Stage 5 — Implementation plan

Each phase is independently verifiable (green CI per phase, including new unit +
integration tests). Phases A–C are mutually independent; D depends on A
(axis flags in snapshot); E depends on C (membership) and D (variant tables);
F depends on B + E.

### Phase A — Enrich ProductType↔Attribute junction
- **Features:** product_type, product (snapshot consumption), attribute (none).
- **Solves:** P-02, P-06 (completeness half), P-07 (archived-attach).
- **DB:** M1. **Breaking:** product-create completeness (D9); attach request additive.
- **Tests:** attach/detach with flags; snapshot shape; create-product missing-required → 422;
  removing required value → 422; archived-attribute attach → 422.

### Phase B — Explicit category filter configuration
- **Features:** category (+ attribute read contract), integrations (new adapter method/port).
- **Solves:** P-01, P-08, P-09.
- **DB:** M2 (+ optional one-time backfill from current type links, preserving today's
  visible behavior as explicit data). **Breaking:** endpoint semantics (documented above).
- **Tests:** config CRUD + ordering; GET returns configured order, Active-only attributes
  and options; reorder conflict handling; seed-from-type convenience (if approved).

### Phase C — Multi-category product membership
- **Features:** product, category (existence port already exists pattern-wise).
- **Solves:** P-04. **DB:** M3. **Breaking:** product payloads (`category_ids[]`).
- **Tests:** membership set/replace; duplicate membership rejection (PK); filter by
  category returns multi-homed products once; category delete removes memberships only.

### Phase D — ProductVariant core
- **Features:** new `product_variant`; product (price/stock guard port).
- **Solves:** P-05, P-11, P-07 (variant side).
- **DB:** M4. **Breaking:** product price/stock writes locked in variable mode (D4).
- **Tests:** full-combination enforcement; axis eligibility; inactive option/attribute
  rejection; duplicate combination → conflict (incl. concurrent-insert integration test
  relying on the unique backstop); simple↔variable transitions both directions;
  variant deactivate/reactivate guards.

### Phase E — Variant-aware attribute filtering on `GET /products`
- **Features:** product (read side), product_variant (underlying tables only).
- **Solves:** P-12. **DB:** M5 indexes. **Breaking:** none (additive params).
- **Tests:** OR-within / AND-across; **cross-variant negative test** (Black in A +
  256GB in B must not match); simple-mode product-level axis matching; no duplicates
  with multiple matching variants; pagination count correctness; category scoping.

### Phase F — Dynamic facets
- **Features:** category (endpoint orchestration), product (facet aggregation queries).
- **Solves:** future-proofing §3.8. **DB:** none new.
- **Tests:** counts per option incl. variant-sourced options (distinct products),
  inactive options excluded, works with/without active selections.

### Phase G (deferred decision) — MultiSelect
Either (i) support properly: option-value rows
`product_attribute_values(product_id, attribute_id, option_id)` PK including option,
free-form values split out, validator/aggregate rework — or (ii) remove MultiSelect
from the domain enum and validator until a real need appears. **Not required by any
current requirement; decide separately.** (P-03)

---

## Decisions requested

| # | Decision | Recommendation |
|---|---|---|
| D1 | Category filters: explicit config (this proposal) vs keep type-derived | **Explicit** (requirement §3); seed-from-type as one-time convenience only. `product_type_id` stays informational. |
| D2 | Variant-axis & required flags: on the junction per type (proposal) vs global on Attribute | **Per-type junction** — same attribute can be an axis for one type and plain for another. |
| D3 | Variant must specify **all** axes (full combination) vs any subset | **Full combination** — unambiguous identity, matches combination-key uniqueness. |
| D4 | Product price/stock while variants exist: reject writes (proposal) vs store-but-ignore | **Reject with explicit error** — one source of truth, no silent divergence. |
| D5 | Axis attributes at product level: allowed in simple mode, rejected once variants exist; filters match product-level only in simple mode | **As stated** — preserves simple black-phone use case, avoids double truth. |
| D6 | Multi-category now (Phase C) + exact-membership filtering; subtree-inclusive mode later | **Yes** — required by §2/§7; subtree mode is additive later. |
| D7 | MultiSelect: defer to Phase G decision | **Defer** — keep DB block; no requirement needs it now. |
| D8 | SKU: optional, globally unique where present (partial index) | **Yes.** |
| D9 | Required attributes enforced at product creation (no product draft state exists) | **Yes for v1**; revisit if/when product lifecycle (P-13) is approved. |
| D10 | Variant currency stored per variant, defaulted from product at creation | **Yes** — mirrors price/stock independence. |

Assumptions honored: no speculative features (no product status, no events/microservice
extraction work, no range filters in v1 — P-10 noted), SKU/stock semantics only as
specified, and every established correct pattern (ports, locking, validator depth,
composite FKs) is retained.

**No code has been changed for this proposal. Implementation starts only after your
approval — please confirm or adjust D1–D10 (and Phase G), and I will execute phase by
phase, each landing green before the next begins.**

---

## Implementation status (addendum)

Phases A–D above are implemented and on `main`: enriched
ProductType↔Attribute junction (required/variant-axis flags), explicit
category filter configuration with seed-from-type, multi-category product
membership (exact membership), and the ProductVariant core with the
type-row → product-row locking protocol and stocked-variant deletion
guards.

A pre-Phase-E hardening pass then closed the consistency gaps the
implementation phases left open:

- **Product creation is transactionally consistent** with the product
  type's current status/links/required attributes (type row locked and
  re-read inside the insert transaction).
- **Attribute/option lifecycle is enforced at reference creation**
  (product insert, changed-value updates, variant insert) by locking the
  referenced attribute rows on the writing transaction's own connection —
  no nested pool checkout remains in variant creation or in
  product-type attach/detach (variant-existence checks read on the same
  connection under the type lock).
- **Production fails closed without `ADMIN_API_KEY`**; unauthenticated
  writes exist only via the explicit `APP_ENV=development` +
  `ALLOW_UNAUTHENTICATED_WRITES=true` local opt-in.
- **`ActivateProductType` batch-validates linked attributes**: missing or
  archived links always block; axis and required links must be active;
  draft optional links may remain (documented policy — creation-time
  checks still refuse draft references).
- **Category facet replacement is serialized** on the category row lock,
  and new facet configuration (set + seed) is restricted to active
  `select` attributes for Phase E v1.
- **Variant responses** (embedded and standalone) nest attribute/option
  details, batch-loaded without N+1, with historical reads preserved.
- Docker readiness uses `/ready`; the image binds `0.0.0.0:3000`;
  CI gained a RustSec dependency-audit job.
- Product→category membership is an **unordered set** (no `sort_order`);
  responses order by `(created_at, category_id)` for stability only.

**Phase E (variant-aware filtering on `GET /products`) is planned but
not implemented**, and its decision questions remain open. Phase F
(dynamic facet counts) and Phase G (MultiSelect) likewise remain future
work; nothing in the hardening pass implements filtering.

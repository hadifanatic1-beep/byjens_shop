# byjens_shop

A shop backend built with Axum + Diesel (async, PostgreSQL), structured as
feature modules with clean architecture layers
(`domain → application → infrastructure → presentation`):

- `category` — hierarchical categories (tree, children, subtree, move, reorder)
- `attribute` — product attributes and their options (draft/active/archived lifecycle)
- `product_type` — product types grouping the attributes a product may carry
- `product` — products with attribute values, categories, price, stock, and images

## Running

```bash
cp .env.example .env        # fill in real values (see Environment below)
docker compose up -d        # PostgreSQL on 127.0.0.1:5432
cargo run                   # http://127.0.0.1:3000
```

Pending database migrations are applied automatically on startup
(they are embedded in the binary), so no separate migration step is
needed — locally or in the container. `diesel migration run` is still
fine to run by hand if you prefer.

Or run the API in a container (the `Dockerfile` builds it and runs it as a
non-root user with a healthcheck):

```bash
docker build -t byjens_shop .
docker run --rm -p 3000:3000 --env-file .env byjens_shop
```

> **Security note:** an early version of this repository committed a real
> database password in `compose.yaml`/README examples. That password must
> be treated as compromised and rotated; it no longer appears in the tree,
> and `docker compose` now refuses to start without `POSTGRES_PASSWORD`
> from your environment.

## Environment variables

| Variable               | Required | Default       | Notes |
| ---------------------- | -------- | ------------- | ----- |
| `DATABASE_URL`         | yes      | —             | Postgres connection string for the API |
| `POSTGRES_USER`        | compose  | `byjens_shop` | Used by `docker compose` |
| `POSTGRES_PASSWORD`    | compose  | — (required)  | No default on purpose |
| `POSTGRES_DB`          | compose  | `byjens_shop` | Used by `docker compose` |
| `APP_ENV`              | no       | `production`  | `production` (default, fails closed) or `development` |
| `SERVER_ADDRESS`       | no       | `127.0.0.1:3000` | The Docker image sets `0.0.0.0:3000`; local default stays loopback |
| `ADMIN_API_KEY`        | **yes (production)** | — | Bearer token required for mutating requests; startup fails without it in production; see **Authentication** |
| `ALLOW_UNAUTHENTICATED_WRITES` | no | `false` | Local-dev opt-in only: with `APP_ENV=development` and `true`, the server starts without `ADMIN_API_KEY`. Ignored in production |
| `DB_POOL_MAX_SIZE`     | no       | `10`          | Postgres pool size |
| `REQUEST_TIMEOUT_SECS` | no       | `30`          | Per-request timeout |
| `CORS_ALLOWED_ORIGINS` | no       | — (disabled)  | Comma-separated allowed browser origins |

## Authentication

Read endpoints (`GET`) are public. Every mutating request
(`POST`/`PUT`/`PATCH`/`DELETE`) requires the admin key:

```bash
curl -X POST http://127.0.0.1:3000/products \
  -H "Authorization: Bearer $ADMIN_API_KEY" \
  -H 'content-type: application/json' -d '{ ... }'
# `x-api-key: <key>` is accepted as an alternative header.
```

Missing/wrong keys get `401 UNAUTHORIZED` (`application/problem+json`).

Authentication **fails closed**: when `ADMIN_API_KEY` is missing or
empty, startup refuses to run — in production always, and in
development unless you explicitly opt into unauthenticated local
writes with `APP_ENV=development` plus
`ALLOW_UNAUTHENTICATED_WRITES=true` (the startup log warns loudly in
that mode). Never use the bypass outside a throwaway local database.
Set a long random key in real deployments, treat it as a secret
(keep it in `.env`, which is git-ignored — never commit it), and
rotate it immediately if it is ever exposed or committed by mistake.

Other operational endpoints:

| Method | Path      | Description |
| ------ | --------- | ----------- |
| `GET`  | `/health` | Liveness probe (always `200 {"status":"ok"}`) |
| `GET`  | `/ready`  | Readiness probe (`200` only when the DB pool answers, else `503 NOT_READY`) |

Requests also have a 30s (configurable) timeout and a 1 MiB body limit.

## Tests

```bash
cargo test                                        # unit tests (domain, use cases, requests, HTTP layer)
TEST_DATABASE_URL=postgres://byjens_shop:change-me@localhost:5432/byjens_shop_test \
  cargo test --test category_repository --test attribute_repository \
    --test attribute_read_repository --test product_repository \
    --test product_type_repository --test product_variant_repository \
    --test http_integration
```

Integration tests expect a migrated `byjens_shop_test` database (see
`tests/common/database.rs`) and clean up the rows they create. CI
(`.github/workflows/ci.yml`) runs `cargo fmt --check`, `cargo clippy -D warnings`,
a RustSec dependency audit (`cargo audit`, also runnable locally via
`cargo install cargo-audit --locked && cargo audit`), and the full test
suite against a Postgres service on pull requests targeting `main` or
`development`. Feature-branch pushes do not run CI separately; each new
commit is validated by the pull request checks. `tests/http_integration.rs`
drives the real router over HTTP (auth gating, hardening error codes,
nested variant option details).

## Architecture rules

The codebase follows hexagonal (ports & adapters) architecture per
feature (`domain` → `application` → `infrastructure`/`presentation`).
Cross-feature rules:

- A feature talks to another feature only through a port **defined by
  the consuming feature** in its `application/ports`, returning validated outcomes — never the other feature's domain models or repository ports.
- A port is owned by its consuming feature. The adapter translating it
  to the provider's application capability lives in
  `src/integrations/<consumer>_<provider>`, not in either feature's
  infrastructure; provider domain models and repository ports do not
  leak into the consumer.
- Consumer-facing request/outcome/rejection types live beside the
  consumer-owned port. `src/shared/kernel` is reserved for genuinely
  cross-feature identity types, not feature-specific application contracts.
- Application layers never import another feature's `application` or
  `infrastructure`. The only shared types are value-object IDs
  (e.g. product references attributes by `AttributeId`, categories by
  `CategoryId` — both live in `src/shared/kernel` and are re-exported by
  their owning feature's domain).
- Application layers are transport-agnostic: they never touch
  `shared::http`. PATCH intent travels as `shared::patch::FieldPatch`
  (`Unchanged` / `Clear` / `Set`), and presentation converts its wire
  representation (`NullableField`) into it.
- HTTP handlers use the shared extractors (`ValidatedJson`,
  `ValidatedQuery`, `ApiPath`) instead of bare `Json`/`Query`/`Path`,
  so validation and error shaping happen in one place.
- Concrete adapters are wired only in the composition root
  (`src/app/bootstrap.rs`); feature states (`state.rs`) receive ports.

## Categories

| Method   | Path                              | Description |
| -------- | --------------------------------- | ----------- |
| `POST`   | `/categories`                     | Create a category |
| `GET`    | `/categories/root`                | Root categories |
| `GET`    | `/categories/tree`                | Whole category tree |
| `GET`    | `/categories/slug/{slug}`         | Get by slug |
| `GET`    | `/categories/{id}`                | Get by id |
| `PATCH`  | `/categories/{id}`                | Update details (optimistic locking on `updated_at`, `409 CATEGORY_CONCURRENTLY_MODIFIED`) |
| `DELETE` | `/categories/{id}`                | Delete (rejected while it has children) |
| `PATCH`  | `/categories/{id}/move`           | Move to a new parent |
| `PATCH`  | `/categories/{id}/sort`           | Reorder among siblings |
| `GET`    | `/categories/{id}/children`       | Direct children |
| `GET`    | `/categories/{id}/subtree`        | Node plus all descendants |
| `GET`    | `/categories/{id}/attributes`     | Storefront filter attributes (explicit category configuration) |
| `PUT`    | `/categories/{id}/attributes`     | Replace the category's filter configuration (ordered attribute ids) |
| `DELETE` | `/categories/{id}/attributes/{attribute_id}` | Remove one filter attribute |
| `POST`   | `/categories/{id}/attributes/seed-from-product-type` | One-time copy of the product type's links into the filter configuration |

Categories carry `created_at`/`updated_at` like the other aggregates;
descriptions are trimmed, blank becomes `null`, and the 2000-character
limit is enforced in the domain and by a database `CHECK` constraint.

A category may carry an optional `product_type_id` (in the create body, or
via PATCH where `null` clears it). It must reference an existing product
type (`422 PRODUCT_TYPE_NOT_FOUND`) and is purely informational: it
declares which attributes products in the category are expected to carry,
without overriding each product's own `product_type_id`, and it does not
determine the category's storefront filters (see below). Deleting that
product type resets the column to `null`.

Each category owns an explicit storefront filter configuration
(`category_attribute_filters`): which attributes shoppers can filter by,
and in which order. It is independent of the informational
`product_type_id` association — changing a product type's linked
attributes never changes a category's filters.

`GET /categories/{id}/attributes` returns the category's configured filter
attributes in configured order — `code`, titles (`title_fa`/`title_en`),
`data_type`, `unit`, and for select attributes their **active** options —
for building filter UIs. Only active attributes and active options are
exposed; a configured attribute that is no longer active is skipped. A
category without configured filters returns an empty list. (Admin/historical
attribute reads keep their separate contract and still show inactive data.)

`PUT /categories/{id}/attributes` with body `{"attribute_ids": [...]}` replaces
the whole configuration atomically under the category row lock (empty list
clears it); every attribute must exist (`404 ATTRIBUTE_NOT_FOUND`), be
active (`422 CATEGORY_FILTER_ATTRIBUTE_NOT_ACTIVE`), and be a **`select`**
attribute (`422 CATEGORY_FILTER_ATTRIBUTE_TYPE_NOT_SUPPORTED` otherwise —
Phase E v1 supports select facets only), duplicates are rejected (`422
CATEGORY_FILTER_DUPLICATE_ATTRIBUTE`), and the response is the resolved
storefront definitions in the new order. `DELETE
/categories/{id}/attributes/{attribute_id}` removes one entry (`404
CATEGORY_FILTER_NOT_FOUND` when absent). `POST
/categories/{id}/attributes/seed-from-product-type` is a one-time convenience
that copies the category's product type links into its configuration (`422
CATEGORY_PRODUCT_TYPE_NOT_SET` when the category has no product type;
the same active-`select` eligibility rule applies, and a rejected seed
leaves the existing configuration untouched);
afterwards the two evolve independently. Existing deployments were backfilled
from the previously derived behavior by the migration, so visible filters did
not change at deploy time — only their source of truth did.

Filtering products by attribute values is not implemented yet.

## Attributes

| Method   | Path                                                        | Description |
| -------- | ----------------------------------------------------------- | ----------- |
| `POST`   | `/attributes`                                               | Create (with optional options) |
| `GET`    | `/attributes?search=&status=&data_type=&page=&per_page=`    | Paginated, filterable list |
| `GET`    | `/attributes/code/{code}`                                   | Get by code |
| `GET`    | `/attributes/{id}`                                          | Get by id |
| `PATCH`  | `/attributes/{id}`                                          | Update details |
| `PATCH`  | `/attributes/{id}/unit`                                     | Change unit (draft only) |
| `POST`   | `/attributes/{id}/activate`                                 | Activate |
| `POST`   | `/attributes/{id}/archive`                                  | Archive |
| `POST`   | `/attributes/{id}/options`                                  | Add an option |
| `PATCH`  | `/attributes/{id}/options/{option_id}`                      | Update option details |
| `POST`   | `/attributes/{id}/options/{option_id}/activate`             | Activate option |
| `POST`   | `/attributes/{id}/options/{option_id}/deactivate`           | Deactivate option |
| `PATCH`  | `/attributes/{id}/options/{option_id}/sort`                 | Reorder option |

Data types: `text`, `number`, `boolean`, `select`, `multi_select`.
`multi_select` remains a representable draft data type for future
compatibility, but cannot be activated or assigned to products — both
the Attribute domain rules and a PostgreSQL check constraint enforce
that until the Product aggregate, API contract, and persistence model
support multiple option IDs.

## Products

| Method   | Path                                        | Description |
| -------- | ------------------------------------------- | ----------- |
| `POST`   | `/products`                                 | Create a product (optionally with attribute values) |
| `GET`    | `/products?page=1&per_page=20&category_id={uuid}&search=phone` | Paginated list, optionally filtered by exact category membership and case-insensitive title/slug search |
| `GET`    | `/products/{id}`                            | Get a product by id |
| `GET`    | `/products/slug/{slug}`                     | Get a product by slug |
| `PATCH`  | `/products/{id}`                            | Update details, categories, price, stock, or images |
| `DELETE` | `/products/{id}`                            | Delete a product (attribute values and images cascade) |
| `PUT`    | `/products/{id}/attributes/{attribute_id}`  | Set an attribute value (option or free-form) |
| `DELETE` | `/products/{id}/attributes/{attribute_id}`  | Remove an attribute value |
| `POST`   | `/products/{id}/variants`                  | Create a variant (axis combination) |
| `GET`    | `/products/{id}/variants`                  | List a product's variants |
| `GET`    | `/products/{id}/variants/{variant_id}`     | Get a variant |
| `PATCH`  | `/products/{id}/variants/{variant_id}`     | Update variant SKU, price, or stock (combination is immutable) |
| `DELETE` | `/products/{id}/variants/{variant_id}`     | Delete a variant (rejected while it has positive stock) |

Create a product with attribute values:

```bash
curl -X POST http://127.0.0.1:3000/products \
  -H "Authorization: Bearer $ADMIN_API_KEY" \
  -H 'content-type: application/json' \
  -d '{
    "title_fa": "گوشی هوشمند",
    "title_en": "Smartphone",
    "slug": "smartphone",
    "description": "A smartphone",
    "product_type_id": "<product-type-id>",
    "category_ids": ["<category-id>"],
    "price_minor": 12990000,
    "currency": "IRR",
    "stock_quantity": 25,
    "images": [
      { "url": "https://example.com/phone.png", "alt_text": "Smartphone front" }
    ],
    "attribute_values": [
      { "attribute_id": "<color-attribute-id>", "option_id": "<red-option-id>" },
      { "attribute_id": "<warranty-attribute-id>", "value": "18 months warranty" }
    ]
  }'
```

Commerce fields:

- `product_type_id` — required; must reference an existing **active**
  product type (`422 PRODUCT_TYPE_NOT_FOUND` /
  `PRODUCT_TYPE_NOT_ACTIVE` otherwise), and it cannot be changed
  afterwards. Every attribute value on the product must belong to
  that type's linked attributes (`422
  ATTRIBUTE_NOT_ALLOWED_FOR_PRODUCT_TYPE` otherwise) — see
  Product types below.
- `category_ids` — categories the product belongs to (many-to-many via
  `product_categories`; duplicates are ignored). Every id must reference
  an existing category (`422 PRODUCT_CATEGORY_NOT_FOUND` otherwise).
  Membership is **exact**: a product in a child category is not a member
  of its parent (and vice versa), neither for responses nor for the
  `?category_id=` list filter. Deleting a category removes only its
  memberships; the products survive. In a `PATCH`, omitting `categories`
  leaves memberships unchanged, `[]` clears them all, and a list replaces
  them atomically. Product responses carry `category_ids` (array) instead
  of the former single `category_id`. Membership is an **unordered set**:
  there is intentionally no merchandising `sort_order` per product —
  responses order ids deterministically by `(created_at, category_id)`
  for stability only. (A real per-product category ordering would need a
  `sort_order` column plus API decisions; it is not currently promised.)
- `price_minor` — amount in the currency's smallest unit (e.g. rial for
  IRR); must not be negative. `currency` is a three-letter code,
  normalized to uppercase (default `IRR`).
- `stock_quantity` — must not be negative.
- `images` — ordered list of `{url, alt_text}`; URLs must be absolute
  `http(s)://` URLs or site-relative paths, unique per product
  (enforced in the domain and by database constraints). In a `PATCH`,
  providing `images` replaces the whole list.

Attribute values are validated against the `attribute` feature: the
attribute must be **active**, an `option_id` must belong to the attribute
and be active (select-like attributes), and a free-form `value` must match
the attribute data type (`number` values must be numeric, `boolean` values
must be `true`/`false`). Exactly one of `option_id` / `value` is required,
and each attribute can have at most one value per product.

Product responses embed the product's `attributes`, resolved from the
attribute feature through the product's catalog port: each attribute
carries its display details (id-less) and the product's `values` for
it, where a value is either the selected attribute option or the
free-form value stored on the product:

```json
"attributes": [
  {
    "code": "color",
    "title_fa": "رنگ",
    "title_en": "Color",
    "data_type": "select",
    "unit": null,
    "values": [
      { "code": "red", "title_fa": "قرمز", "title_en": "Red" }
    ]
  },
  {
    "code": "warranty",
    "title_fa": "گارانتی",
    "title_en": "Warranty",
    "data_type": "text",
    "unit": null,
    "values": [ "18 months warranty" ]
  }
]
```

If the attribute (or the selected option) has been deleted since the
value was stored, that value is omitted from the response.

Variant responses (embedded in product responses, and the standalone
`/products/{id}/variants` endpoints) present each axis selection with
its ids **and** nested details, batched in one catalog call:

```json
"variants": [
  {
    "id": "...", "sku": "VAR-1", "price_minor": 129900, "stock_quantity": 7,
    "options": [
      {
        "attribute_id": "...", "option_id": "...",
        "attribute": { "id": "...", "code": "color", "data_type": "select", "unit": null, "...": "..." },
        "option": { "id": "...", "code": "red", "title_en": "Red", "...": "..." }
      }
    ]
  }
]
```

The nested `attribute`/`option` objects are `null` only when the
referenced row no longer exists; historical variants are otherwise
shown exactly as stored, including options deactivated later.

Product and category updates use optimistic locking
on `updated_at`: if the record is modified concurrently, the later write
fails with `409 PRODUCT_CONCURRENTLY_MODIFIED` /
`409 CATEGORY_CONCURRENTLY_MODIFIED` instead of silently overwriting the
earlier change. Attribute aggregates use the same mechanism
(`409 ATTRIBUTE_CONCURRENTLY_MODIFIED`), while category hierarchy
mutations are serialized with a transaction-scoped advisory lock.

Attribute value eligibility rests on two layers. Before writing,
use cases validate candidates against the attribute feature through the
`AttributeCatalog` port (one batched call). That check alone would race
with a concurrent deactivate/archive, so the write itself revalidates
**inside its transaction on its own connection**: product creation locks
the product type row first (the established type → product → attribute
lock order), re-reads the type's current status, links, and required
attributes, then locks every referenced attribute row and re-checks that
the attribute and any referenced option are active. The same
changed-value revalidation runs when `PUT .../attributes/{attribute_id}`
sets a new value. A lifecycle change that commits first makes the
in-flight write fail (e.g. `422 ATTRIBUTE_NOT_ACTIVE`); one that starts
later waits for the locks. Existing stored values are grandfathered:
later deactivation/archival never rewrites them and reads keep showing
them — only *new* references are refused. Product creation likewise
fails inside its transaction if the product type was archived or its
links changed concurrently (`422 PRODUCT_TYPE_NOT_ACTIVE` /
`422 PRODUCT_REQUIRED_ATTRIBUTES_MISSING` /
`422 ATTRIBUTE_NOT_ALLOWED_FOR_PRODUCT_TYPE`).

Product owns the outbound `AttributeCatalog` port and its consumer-facing value
contracts. Attribute exposes an application-level batch validator and batch
read port; the adapter translating between them lives in
`src/integrations/product_attribute`, wired from `src/app/bootstrap.rs`.
No cross-feature transaction is needed for the revalidation above:
Product's repositories lock and read the referenced rows on their own
transaction connection, under the same lock ordering the variant flows
already used, without depending on Attribute's repositories.

## Errors

Errors use RFC 9457 problem details (`application/problem+json`) with a
stable machine-readable `code`. Codes used by the API:

`UNAUTHORIZED`, `NOT_READY`, `INVALID_REQUEST_BODY`, `INVALID_QUERY`,
`INVALID_PATH_PARAMETER`, `VALIDATION_ERROR`, `INTERNAL_SERVER_ERROR`,
`CATEGORY_NOT_FOUND`, `CATEGORY_PARENT_NOT_FOUND`,
`CATEGORY_SLUG_ALREADY_EXISTS`, `CATEGORY_HAS_CHILDREN`,
`CATEGORY_CIRCULAR_HIERARCHY`, `CATEGORY_CONCURRENTLY_MODIFIED`,
`CATEGORY_VALIDATION_ERROR`, `CATEGORY_INVALID`,
`ATTRIBUTE_NOT_FOUND`, `ATTRIBUTE_CODE_ALREADY_EXISTS`,
`ATTRIBUTE_NOT_ACTIVE`, `ATTRIBUTE_INVALID`,
`ATTRIBUTE_MULTI_SELECT_NOT_SUPPORTED`, `ATTRIBUTE_OPTIONS_NOT_SUPPORTED`,
`ATTRIBUTE_OPTION_REQUIRED`, `ATTRIBUTE_OPTION_NOT_FOUND`,
`ATTRIBUTE_OPTION_NOT_ACTIVE`, `ATTRIBUTE_OPTION_CODE_ALREADY_EXISTS`,
`ATTRIBUTE_OPTION_SORT_ORDER_CONFLICT`, `ATTRIBUTE_VALUE_INVALID`,
`ATTRIBUTE_CONCURRENTLY_MODIFIED`,
`PRODUCT_NOT_FOUND`, `PRODUCT_SLUG_ALREADY_EXISTS`,
`PRODUCT_CONCURRENTLY_MODIFIED`, `PRODUCT_CATEGORY_NOT_FOUND`,
`PRODUCT_INVALID`, `PRODUCT_ATTRIBUTE_VALUE_NOT_FOUND`,
`PRODUCT_TYPE_NOT_FOUND`, `PRODUCT_TYPE_NOT_ACTIVE`,
`PRODUCT_TYPE_CODE_ALREADY_EXISTS`, `PRODUCT_TYPE_CONCURRENTLY_MODIFIED`,
`PRODUCT_TYPE_ARCHIVED`, `PRODUCT_TYPE_INVALID`,
`PRODUCT_TYPE_ATTRIBUTE_ALREADY_EXISTS`,
`PRODUCT_TYPE_ATTRIBUTE_NOT_FOUND`,
`ATTRIBUTE_NOT_ALLOWED_FOR_PRODUCT_TYPE`,
`PRODUCT_REQUIRED_ATTRIBUTES_MISSING`, `PRODUCT_REQUIRED_ATTRIBUTE_CANNOT_BE_REMOVED`,
`PRODUCT_IS_VARIABLE`, `PRODUCT_HAS_AXIS_VALUES`, `PRODUCT_HAS_STOCK`,
`PRODUCT_TYPE_ATTRIBUTE_NOT_SELECT`, `PRODUCT_TYPE_ATTRIBUTE_ARCHIVED`,
`PRODUCT_TYPE_HAS_NO_VARIANT_AXES`, `PRODUCT_TYPE_HAS_VARIANTS`,
`PRODUCT_TYPE_LINKED_ATTRIBUTE_NOT_FOUND`, `PRODUCT_TYPE_LINKED_ATTRIBUTE_NOT_ACTIVE`,
`CATEGORY_FILTER_ATTRIBUTE_NOT_ACTIVE`, `CATEGORY_FILTER_ATTRIBUTE_TYPE_NOT_SUPPORTED`,
`CATEGORY_FILTER_DUPLICATE_ATTRIBUTE`, `CATEGORY_FILTER_NOT_FOUND`,
`CATEGORY_PRODUCT_TYPE_NOT_SET`,
`VARIANT_NOT_FOUND`, `VARIANT_ATTRIBUTE_NOT_AXIS`, `VARIANT_COMBINATION_INCOMPLETE`,
`VARIANT_DUPLICATE_ATTRIBUTE`, `VARIANT_AXES_CHANGED`, `VARIANT_COMBINATION_ALREADY_EXISTS`,
`VARIANT_SKU_ALREADY_EXISTS`, `VARIANT_HAS_STOCK`, `VARIANT_CONCURRENTLY_MODIFIED`.

## Product types

A product type (e.g. "smartphone", "laptop") groups the attributes a
product of that kind may carry. Attributes stay global and are linked
to any number of product types (many-to-many); a product can only set
values for attributes linked to its own type.

| Method   | Path                                                     | Description |
| -------- | -------------------------------------------------------- | ----------- |
| `POST`   | `/product-types`                                         | Create a product type (starts as draft) |
| `GET`    | `/product-types?page=1&per_page=20&status=active&search=phone` | Paginated list, optionally filtered by status and case-insensitive title/code search |
| `GET`    | `/product-types/code/{code}`                             | Get a product type by code |
| `GET`    | `/product-types/{id}`                                    | Get a product type by id (includes linked attribute ids) |
| `PATCH`  | `/product-types/{id}`                                    | Update code, titles, or description |
| `POST`   | `/product-types/{id}/activate`                           | Activate a draft type (products can now reference it) |
| `POST`   | `/product-types/{id}/archive`                            | Archive a type (immutable; existing products keep working) |
| `GET`    | `/product-types/{id}/attributes`                         | List attributes linked to the type |
| `POST`   | `/product-types/{id}/attributes/{attribute_id}`          | Link an attribute to the type |
| `DELETE` | `/product-types/{id}/attributes/{attribute_id}`          | Unlink an attribute from the type |

The `code` is unique and must be kebab-case (`^[a-z0-9]+(-[a-z0-9]+)*$`).
List responses include an `attributes_count` per type.

Linking accepts an optional JSON body, e.g.
`{"is_required": true, "is_variant_axis": true}` (both flags default to
`false`; omitting the body preserves the previous behavior). A link with
`is_required` must have a value on every product creation of that type
(`422 PRODUCT_REQUIRED_ATTRIBUTES_MISSING`), and removing such a value
afterwards is rejected (`422 PRODUCT_REQUIRED_ATTRIBUTE_CANNOT_BE_REMOVED`).
Variant-axis attributes are exempt from the product-level requirement —
their value belongs to variants created later. Only `select` attributes may
be variant axes (`422 PRODUCT_TYPE_ATTRIBUTE_NOT_SELECT`), and archived
attributes cannot be linked (`422 PRODUCT_TYPE_ATTRIBUTE_ARCHIVED`). Both
flags are included in `GET /product-types/{id}/attributes` responses.

Activation (`POST /product-types/{id}/activate`) batch-validates the
linked attributes before flipping the status: a missing or archived
linked attribute always blocks it (`422
PRODUCT_TYPE_LINKED_ATTRIBUTE_NOT_FOUND` / `422
PRODUCT_TYPE_LINKED_ATTRIBUTE_NOT_ACTIVE`); variant-axis and required
attributes must additionally be active. Draft *optional* (non-required,
non-axis) attributes may stay linked across activation — linking draft
attributes remains allowed, and product/variant creation independently
refuses draft attributes, so an active type can never make an unusable
attribute referenceable.

Successful responses (except `/health` and `/ready`) use the envelope
`{"body": ..., "message": ..., "code": ...}`.

## Roadmap

Not implemented yet (deliberately, pending product decisions):

- Attribute-based product **filtering** (Phase E): the category filter
  configuration above is the admin-side groundwork (active `select`
  attributes only); the storefront query API, facet counts, and its
  decision questions are planned but **not implemented** — filtering by
  attribute values is not currently possible through the API.

- Customer accounts, carts, orders, and payment-provider integration
  (the commerce fields above — categories, price, stock — are the first
  building blocks for them).
- Full `multi_select` attribute support in the Product aggregate.
- Category-tree caching if catalog sizes make the recursive query +
  in-memory build noticeable.

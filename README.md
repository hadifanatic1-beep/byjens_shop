# byjens_shop

A shop backend built with Axum + Diesel (async, PostgreSQL), structured as
feature modules with clean architecture layers
(`domain → application → infrastructure → presentation`):

- `category` — hierarchical categories (tree, children, subtree, move, reorder)
- `attribute` — product attributes and their options (draft/active/archived lifecycle)
- `product` — products with attribute values

## Running

```bash
docker compose up -d                      # PostgreSQL on localhost:5432
cp .env.example .env                      # or export DATABASE_URL (see below)
diesel migration run
cargo run                                 # http://127.0.0.1:3000
```

Environment variables:

| Variable         | Required | Default             |
| ---------------- | -------- | ------------------- |
| `DATABASE_URL`   | yes      | —                   |
| `SERVER_ADDRESS` | no       | `127.0.0.1:3000`    |

Example `.env`:

```dotenv
DATABASE_URL=postgres://byjens_shop:44561584a@localhost:5432/byjens_shop
```

## Tests

```bash
cargo test                                        # unit tests (domain, use cases, requests)
TEST_DATABASE_URL=postgres://byjens_shop:44561584a@localhost:5432/byjens_shop_test \
  cargo test --test category_repository --test attribute_repository \
    --test attribute_read_repository --test product_repository
```

Integration tests expect a migrated `byjens_shop_test` database (see
`tests/common/database.rs`) and clean up the rows they create.

## Architecture rules

The codebase follows hexagonal (ports & adapters) architecture per
feature (`domain` → `application` → `infrastructure`/`presentation`).
Cross-feature rules:

- A feature talks to another feature only through a port **defined by
  the consuming feature** in its `application/ports`, returning validated outcomes — never the other feature's domain models or repository ports.
- The **providing** feature implements that port in its own
  `infrastructure` (anti-corruption adapter), reading through its own
  read ports/models and applying its application-layer rules, so provider domain models never
  leak into the consumer feature.
- Cross-feature contract models shared by a port and its provider
  (candidates, validated outcomes, rejections) are defined once in
  `src/shared` application models, never duplicated per feature.
- Application layers never import another feature's `application` or
  `infrastructure`. The only shared types are value-object IDs
  (e.g. product references attributes by `AttributeId`).
- Identity value objects another feature may reference live in
  `src/shared/kernel` (`AttributeId`, `AttributeOptionId`); the owning
  feature re-exports them from its domain, so `product` depends on the
  kernel, never on the `attribute` feature.
- Application layers are transport-agnostic: they never touch
  `shared::http`. PATCH intent travels as `shared::application::patch::FieldPatch`
  (`Unchanged` / `Clear` / `Set`), and presentation converts its wire
  representation (`NullableField`) into it.
- HTTP handlers use the shared extractors (`ValidatedJson`,
  `ValidatedQuery`, `ApiPath`) instead of bare `Json`/`Query`/`Path`,
  so validation and error shaping happen in one place.
- Concrete adapters are wired only in the composition root
  (`src/app/bootstrap.rs`); feature states (`state.rs`) receive ports.

## Products

| Method   | Path                                        | Description                                        |
| -------- | ------------------------------------------- | -------------------------------------------------- |
| `POST`   | `/products`                                 | Create a product (optionally with attribute values) |
| `GET`    | `/products?page=1&per_page=20`              | Paginated product list                              |
| `GET`    | `/products/{id}`                            | Get a product by id                                 |
| `GET`    | `/products/slug/{slug}`                     | Get a product by slug                               |
| `PATCH`  | `/products/{id}`                            | Update product details                              |
| `DELETE` | `/products/{id}`                            | Delete a product (attribute values cascade)         |
| `PUT`    | `/products/{id}/attributes/{attribute_id}`  | Set an attribute value (option or free-form)        |
| `DELETE` | `/products/{id}/attributes/{attribute_id}`  | Remove an attribute value                           |

Create a product with attribute values:

```bash
curl -X POST http://127.0.0.1:3000/products \
  -H 'content-type: application/json' \
  -d '{
    "title_fa": "گوشی هوشمند",
    "title_en": "Smartphone",
    "slug": "smartphone",
    "description": "A smartphone",
    "attribute_values": [
      { "attribute_id": "<color-attribute-id>", "option_id": "<red-option-id>" },
      { "attribute_id": "<warranty-attribute-id>", "value": "18 months warranty" }
    ]
  }'
```

Attribute values are validated against the `attribute` feature: the
attribute must be **active**, an `option_id` must belong to the attribute
and be active (select-like attributes), and a free-form `value` must match
the attribute data type (`number` values must be numeric, `boolean` values
must be `true`/`false`). Exactly one of `option_id` / `value` is required,
and each attribute can have at most one value per product.

Product updates (including attribute-value changes) use optimistic locking
on `updated_at`: if a product is modified concurrently, the later write
fails with `409 PRODUCT_CONCURRENTLY_MODIFIED` instead of silently
overwriting the earlier change.

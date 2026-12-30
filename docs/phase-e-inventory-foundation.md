# Phase E — Inventory Foundation

## Ownership

- Inventory is the sole owner of stock.
- Product owns Product and ProductVariant; Inventory does not import either domain.
- Inventory owns Warehouse, InventoryItem, and warehouse-scoped stock levels.
- Each InventoryItem references one externally-owned SellableItem identity through the `SellableItemReference` integration contract.
- One InventoryItem may have stock at multiple warehouses. A stock level is identified by `(inventory_item_id, warehouse_id)`.

## Persistence rules

- `inventory_items.sellable_item_id` is unique, so a SellableItem can be registered in Inventory at most once.
- The SellableItem reference intentionally has no foreign key to Product's `sellable_items` table. Cross-feature lifecycle coordination must be handled through integration contracts, not by coupling Inventory's schema to Product.
- A missing warehouse stock row means zero stock.
- Stock quantities are non-negative; reserved quantity cannot exceed on-hand quantity.
- Stock-level rows restrict deletion of their InventoryItem or Warehouse.

## Validation

- `cargo fmt --all --check` verifies Rust formatting.
- CI runs Clippy and PostgreSQL-backed unit, doc, and integration tests.

## Deliberately out of scope

This foundation does not implement receipts, issues, adjustments, transfers, reservations, stock movement history, availability APIs/read models, outbox, or automatic Product/SellableItem lifecycle synchronization. Those require separately designed operations and integration phases.

DROP TRIGGER IF EXISTS trg_product_sellable_item_outbox_immutable ON product_sellable_item_outbox;
DROP FUNCTION IF EXISTS prevent_product_outbox_payload_mutation();
DROP TRIGGER IF EXISTS trg_inventory_items_monotonic_lifecycle ON inventory_items;
DROP FUNCTION IF EXISTS prevent_inventory_item_reactivation();

DROP TABLE IF EXISTS inventory_lifecycle_inbox;
DROP INDEX IF EXISTS idx_product_sellable_item_outbox_pending;
DROP TABLE IF EXISTS product_sellable_item_outbox;

ALTER TABLE inventory_items
    DROP CONSTRAINT IF EXISTS chk_inventory_items_retired_revision,
    DROP CONSTRAINT IF EXISTS chk_inventory_items_lifecycle_revision,
    DROP CONSTRAINT IF EXISTS chk_inventory_items_status,
    DROP COLUMN IF EXISTS lifecycle_revision,
    DROP COLUMN IF EXISTS status;

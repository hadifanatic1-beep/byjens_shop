DROP TRIGGER IF EXISTS trg_inventory_stock_levels_consistent ON inventory_stock_levels;
DROP TRIGGER IF EXISTS trg_inventory_stock_movements_consistent ON inventory_stock_movements;
DROP TRIGGER IF EXISTS trg_inventory_stock_movements_no_truncate ON inventory_stock_movements;
DROP TRIGGER IF EXISTS trg_inventory_stock_movements_immutable ON inventory_stock_movements;

DROP FUNCTION IF EXISTS assert_inventory_stock_ledger_consistency();
DROP FUNCTION IF EXISTS prevent_inventory_stock_movement_mutation();

DROP TABLE IF EXISTS inventory_stock_movements;

ALTER TABLE inventory_stock_levels
    DROP CONSTRAINT IF EXISTS ck_inventory_stock_levels_last_movement_sequence,
    DROP COLUMN IF EXISTS last_movement_sequence;

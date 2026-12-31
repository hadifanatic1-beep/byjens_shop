-- E6-B: append-only on-hand movement ledger and StockLevel projection sequence.
ALTER TABLE inventory_stock_levels
    ADD COLUMN last_movement_sequence BIGINT NOT NULL DEFAULT 0,
    ADD CONSTRAINT ck_inventory_stock_levels_last_movement_sequence
        CHECK (last_movement_sequence >= 0);

CREATE TABLE inventory_stock_movements (
    id UUID PRIMARY KEY,
    inventory_item_id UUID NOT NULL,
    warehouse_id UUID NOT NULL,
    sequence BIGINT NOT NULL,
    movement_type VARCHAR(24) NOT NULL,
    quantity_delta BIGINT NOT NULL,
    quantity_before BIGINT NOT NULL,
    quantity_after BIGINT NOT NULL,
    reason_code VARCHAR(32) NULL,
    idempotency_key UUID NOT NULL,
    source_type VARCHAR(48) NULL,
    source_id UUID NULL,
    recorded_at TIMESTAMPTZ NOT NULL,

    CONSTRAINT uq_inventory_stock_movements_item_warehouse_sequence
        UNIQUE (inventory_item_id, warehouse_id, sequence),
    CONSTRAINT uq_inventory_stock_movements_idempotency_key
        UNIQUE (idempotency_key),
    CONSTRAINT fk_inventory_stock_movements_stock_level
        FOREIGN KEY (inventory_item_id, warehouse_id)
        REFERENCES inventory_stock_levels (inventory_item_id, warehouse_id)
        ON DELETE RESTRICT,
    CONSTRAINT ck_inventory_stock_movements_sequence CHECK (sequence > 0),
    CONSTRAINT ck_inventory_stock_movements_type
        CHECK (movement_type IN ('receipt', 'issue', 'adjustment', 'opening_balance')),
    CONSTRAINT ck_inventory_stock_movements_delta CHECK (quantity_delta <> 0),
    CONSTRAINT ck_inventory_stock_movements_before CHECK (quantity_before >= 0),
    CONSTRAINT ck_inventory_stock_movements_after CHECK (quantity_after >= 0),
    CONSTRAINT ck_inventory_stock_movements_arithmetic
        CHECK (quantity_after = quantity_before + quantity_delta),
    CONSTRAINT ck_inventory_stock_movements_reason_format
        CHECK (reason_code IS NULL OR
            (reason_code ~ '^[a-z][a-z0-9_]{0,31}$'
             AND reason_code !~ '__' AND right(reason_code, 1) <> '_')),
    CONSTRAINT ck_inventory_stock_movements_source_format
        CHECK (source_type IS NULL OR
            (source_type ~ '^[a-z][a-z0-9_]{0,47}$'
             AND source_type !~ '__' AND right(source_type, 1) <> '_')),
    CONSTRAINT ck_inventory_stock_movements_source_pair
        CHECK ((source_type IS NULL) = (source_id IS NULL)),
    CONSTRAINT ck_inventory_stock_movements_type_sign
        CHECK (
            (movement_type = 'receipt' AND quantity_delta > 0)
            OR (movement_type = 'issue' AND quantity_delta < 0)
            OR (movement_type = 'adjustment' AND reason_code IS NOT NULL)
            OR (movement_type = 'opening_balance'
                AND sequence = 1
                AND quantity_before = 0
                AND quantity_delta > 0
                AND reason_code = 'opening_balance')
        )
);

-- The unique (item, warehouse, sequence) index also serves descending history
-- reads through a backward B-tree scan; avoid a redundant duplicate index.

-- Existing non-zero balances need an explicit audit fact. The foundation
-- currently has no movement commands, but this also makes the migration safe
-- if any balances were populated manually before E6.
INSERT INTO inventory_stock_movements (
    id, inventory_item_id, warehouse_id, sequence, movement_type,
    quantity_delta, quantity_before, quantity_after, reason_code,
    idempotency_key, source_type, source_id, recorded_at
)
SELECT
    gen_random_uuid(), inventory_item_id, warehouse_id, 1, 'opening_balance',
    on_hand_quantity, 0, on_hand_quantity, 'opening_balance',
    gen_random_uuid(), NULL, NULL, updated_at
FROM inventory_stock_levels
WHERE on_hand_quantity > 0;

UPDATE inventory_stock_levels
SET last_movement_sequence = 1
WHERE on_hand_quantity > 0;

CREATE FUNCTION prevent_inventory_stock_movement_mutation()
RETURNS TRIGGER
LANGUAGE plpgsql
AS $$
BEGIN
    RAISE EXCEPTION 'Inventory stock movement history is append-only'
        USING ERRCODE = 'check_violation';
    RETURN NULL;
END;
$$;

CREATE TRIGGER trg_inventory_stock_movements_immutable
BEFORE UPDATE OR DELETE ON inventory_stock_movements
FOR EACH ROW
EXECUTE FUNCTION prevent_inventory_stock_movement_mutation();

CREATE TRIGGER trg_inventory_stock_movements_no_truncate
BEFORE TRUNCATE ON inventory_stock_movements
FOR EACH STATEMENT
EXECUTE FUNCTION prevent_inventory_stock_movement_mutation();

CREATE FUNCTION assert_inventory_stock_ledger_consistency()
RETURNS TRIGGER
LANGUAGE plpgsql
AS $$
DECLARE
    v_inventory_item_id UUID;
    v_warehouse_id UUID;
    v_stock_sequence BIGINT;
    v_stock_on_hand BIGINT;
    v_latest_sequence BIGINT;
    v_latest_quantity BIGINT;
    v_previous_sequence BIGINT;
    v_previous_quantity BIGINT;
BEGIN
    v_inventory_item_id := NEW.inventory_item_id;
    v_warehouse_id := NEW.warehouse_id;

    IF TG_TABLE_NAME = 'inventory_stock_movements' THEN
        SELECT sequence, quantity_after
        INTO v_previous_sequence, v_previous_quantity
        FROM inventory_stock_movements
        WHERE inventory_item_id = v_inventory_item_id
          AND warehouse_id = v_warehouse_id
          AND sequence < NEW.sequence
        ORDER BY sequence DESC
        LIMIT 1;

        IF FOUND THEN
            IF NEW.sequence <> v_previous_sequence + 1
               OR NEW.quantity_before <> v_previous_quantity THEN
                RAISE EXCEPTION 'Inventory stock movement sequence or balance chain is invalid'
                    USING ERRCODE = 'check_violation';
            END IF;
        ELSIF NEW.sequence <> 1 OR NEW.quantity_before <> 0 THEN
            RAISE EXCEPTION 'First inventory stock movement must start at sequence 1 and zero'
                USING ERRCODE = 'check_violation';
        END IF;
    END IF;

    SELECT last_movement_sequence, on_hand_quantity
    INTO v_stock_sequence, v_stock_on_hand
    FROM inventory_stock_levels
    WHERE inventory_item_id = v_inventory_item_id
      AND warehouse_id = v_warehouse_id;

    IF NOT FOUND THEN
        RAISE EXCEPTION 'Inventory stock movement requires its stock level projection'
            USING ERRCODE = 'check_violation';
    END IF;

    SELECT sequence, quantity_after
    INTO v_latest_sequence, v_latest_quantity
    FROM inventory_stock_movements
    WHERE inventory_item_id = v_inventory_item_id
      AND warehouse_id = v_warehouse_id
    ORDER BY sequence DESC
    LIMIT 1;

    IF NOT FOUND THEN
        IF v_stock_sequence <> 0 OR v_stock_on_hand <> 0 THEN
            RAISE EXCEPTION 'Stock level has a balance without a movement ledger'
                USING ERRCODE = 'check_violation';
        END IF;
    ELSIF v_stock_sequence <> v_latest_sequence
       OR v_stock_on_hand <> v_latest_quantity THEN
        RAISE EXCEPTION 'Stock level projection does not match the movement ledger'
            USING ERRCODE = 'check_violation';
    END IF;

    RETURN NULL;
END;
$$;

CREATE CONSTRAINT TRIGGER trg_inventory_stock_movements_consistent
AFTER INSERT ON inventory_stock_movements
DEFERRABLE INITIALLY DEFERRED
FOR EACH ROW
EXECUTE FUNCTION assert_inventory_stock_ledger_consistency();

CREATE CONSTRAINT TRIGGER trg_inventory_stock_levels_consistent
AFTER INSERT OR UPDATE ON inventory_stock_levels
DEFERRABLE INITIALLY DEFERRED
FOR EACH ROW
EXECUTE FUNCTION assert_inventory_stock_ledger_consistency();

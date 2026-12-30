-- Inventory owns warehouse stock and stores one inventory item for each
-- externally-owned sellable identity. The reference is an opaque UUID:
-- there is intentionally no FK to Product's sellable_items table.
-- Cross-feature lifecycle coordination belongs to integration contracts.
--
-- One inventory item may have stock at many warehouses. A stock row is
-- unique for the (inventory_item, warehouse) pair. Missing rows mean zero.
-- Quantity-changing operations are introduced in a later phase.

CREATE TABLE warehouses (
    id UUID PRIMARY KEY,
    code VARCHAR(32) NOT NULL,
    name VARCHAR(120) NOT NULL,
    status VARCHAR(16) NOT NULL DEFAULT 'active',
    created_at TIMESTAMPTZ NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL,
    CONSTRAINT uq_warehouses_code UNIQUE (code),
    CONSTRAINT ck_warehouses_code_format
        CHECK (code = upper(btrim(code))
            AND code ~ '^[A-Z0-9]+(-[A-Z0-9]+)*$'),
    CONSTRAINT ck_warehouses_name
        CHECK (name = btrim(name)
            AND char_length(name) BETWEEN 1 AND 120),
    CONSTRAINT ck_warehouses_status
        CHECK (status IN ('active', 'inactive')),
    CONSTRAINT ck_warehouses_timestamps
        CHECK (created_at <= updated_at)
);

CREATE TABLE inventory_items (
    id UUID PRIMARY KEY,
    sellable_item_id UUID NOT NULL,
    created_at TIMESTAMPTZ NOT NULL,
    CONSTRAINT uq_inventory_items_sellable_item UNIQUE (sellable_item_id)
);

CREATE TABLE inventory_stock_levels (
    inventory_item_id UUID NOT NULL,
    warehouse_id UUID NOT NULL,
    on_hand_quantity BIGINT NOT NULL DEFAULT 0,
    reserved_quantity BIGINT NOT NULL DEFAULT 0,
    updated_at TIMESTAMPTZ NOT NULL,
    CONSTRAINT pk_inventory_stock_levels PRIMARY KEY (inventory_item_id, warehouse_id),
    CONSTRAINT fk_inventory_stock_levels_item
        FOREIGN KEY (inventory_item_id) REFERENCES inventory_items (id) ON DELETE RESTRICT,
    CONSTRAINT fk_inventory_stock_levels_warehouse
        FOREIGN KEY (warehouse_id) REFERENCES warehouses (id) ON DELETE RESTRICT,
    CONSTRAINT ck_inventory_stock_levels_on_hand CHECK (on_hand_quantity >= 0),
    CONSTRAINT ck_inventory_stock_levels_reserved
        CHECK (reserved_quantity >= 0 AND reserved_quantity <= on_hand_quantity)
);

CREATE INDEX ix_inventory_stock_levels_warehouse
    ON inventory_stock_levels (warehouse_id, inventory_item_id);

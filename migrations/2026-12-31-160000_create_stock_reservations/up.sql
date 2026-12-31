-- E7-B: Inventory-owned reservation aggregate and immutable reservation events.
-- A reservation is scoped to exactly one inventory item at one warehouse.
-- The referenced stock-level row must already exist; a missing row means zero stock.

CREATE TABLE inventory_stock_reservations (
    id UUID PRIMARY KEY,
    inventory_item_id UUID NOT NULL,
    warehouse_id UUID NOT NULL,
    reference_type VARCHAR(48) NOT NULL,
    reference_id UUID NOT NULL,
    idempotency_key UUID NOT NULL,
    quantity BIGINT NOT NULL,
    fulfilled_quantity BIGINT NOT NULL DEFAULT 0,
    released_quantity BIGINT NOT NULL DEFAULT 0,
    expired_quantity BIGINT NOT NULL DEFAULT 0,
    status VARCHAR(16) NOT NULL DEFAULT 'active',
    expires_at TIMESTAMPTZ NULL,
    created_at TIMESTAMPTZ NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL,

    CONSTRAINT uq_inventory_stock_reservations_idempotency_key
        UNIQUE (idempotency_key),
    CONSTRAINT fk_inventory_stock_reservations_stock_level
        FOREIGN KEY (inventory_item_id, warehouse_id)
        REFERENCES inventory_stock_levels (inventory_item_id, warehouse_id)
        ON DELETE RESTRICT,
    CONSTRAINT ck_inventory_stock_reservations_reference_type
        CHECK (reference_type = lower(reference_type)
            AND reference_type ~ '^[a-z][a-z0-9_]{0,47}$'
            AND reference_type !~ '__'
            AND right(reference_type, 1) <> '_'),
    CONSTRAINT ck_inventory_stock_reservations_quantity
        CHECK (quantity > 0),
    CONSTRAINT ck_inventory_stock_reservations_accounting
        CHECK (
            fulfilled_quantity >= 0
            AND released_quantity >= 0
            AND expired_quantity >= 0
            AND fulfilled_quantity + released_quantity + expired_quantity <= quantity
        ),
    CONSTRAINT ck_inventory_stock_reservations_status
        CHECK (
            (status = 'active'
                AND fulfilled_quantity + released_quantity + expired_quantity < quantity)
            OR (status = 'fulfilled'
                AND fulfilled_quantity = quantity
                AND released_quantity = 0
                AND expired_quantity = 0)
            OR (status = 'released'
                AND released_quantity = quantity
                AND fulfilled_quantity = 0
                AND expired_quantity = 0)
            OR (status = 'expired'
                AND expired_quantity > 0
                AND fulfilled_quantity + released_quantity + expired_quantity = quantity)
            OR (status = 'closed'
                AND fulfilled_quantity + released_quantity + expired_quantity = quantity
                AND fulfilled_quantity > 0
                AND released_quantity > 0)
        ),
    CONSTRAINT ck_inventory_stock_reservations_timestamps
        CHECK (created_at <= updated_at AND (expires_at IS NULL OR expires_at > created_at))
);

CREATE INDEX ix_inventory_stock_reservations_stock_scope
    ON inventory_stock_reservations (inventory_item_id, warehouse_id, created_at DESC);

CREATE INDEX ix_inventory_stock_reservations_external_reference
    ON inventory_stock_reservations (reference_type, reference_id);

CREATE INDEX ix_inventory_stock_reservations_active_expiry
    ON inventory_stock_reservations (expires_at, id)
    WHERE status = 'active' AND expires_at IS NOT NULL;

-- Event rows are append-only audit facts. The aggregate row above is the
-- current state; events preserve every reservation/fulfillment/release/expiry.
CREATE TABLE inventory_stock_reservation_events (
    id UUID PRIMARY KEY,
    reservation_id UUID NOT NULL,
    sequence BIGINT NOT NULL,
    event_type VARCHAR(24) NOT NULL,
    quantity BIGINT NOT NULL,
    remaining_quantity BIGINT NOT NULL,
    idempotency_key UUID NOT NULL,
    occurred_at TIMESTAMPTZ NOT NULL,

    CONSTRAINT uq_inventory_stock_reservation_events_sequence
        UNIQUE (reservation_id, sequence),
    CONSTRAINT uq_inventory_stock_reservation_events_idempotency_key
        UNIQUE (idempotency_key),
    CONSTRAINT fk_inventory_stock_reservation_events_reservation
        FOREIGN KEY (reservation_id)
        REFERENCES inventory_stock_reservations (id)
        ON DELETE RESTRICT,
    CONSTRAINT ck_inventory_stock_reservation_events_sequence
        CHECK (sequence > 0),
    CONSTRAINT ck_inventory_stock_reservation_events_type
        CHECK (event_type IN (
            'reserved',
            'partially_fulfilled',
            'fulfilled',
            'partially_released',
            'released',
            'expired',
            'closed'
        )),
    CONSTRAINT ck_inventory_stock_reservation_events_quantity
        CHECK (quantity > 0),
    CONSTRAINT ck_inventory_stock_reservation_events_remaining
        CHECK (remaining_quantity >= 0)
);

CREATE INDEX ix_inventory_stock_reservation_events_history
    ON inventory_stock_reservation_events (reservation_id, sequence DESC);

CREATE FUNCTION prevent_inventory_stock_reservation_event_mutation()
RETURNS TRIGGER
LANGUAGE plpgsql
AS $$
BEGIN
    RAISE EXCEPTION 'Inventory stock reservation events are append-only'
        USING ERRCODE = 'check_violation';
    RETURN NULL;
END;
$$;

CREATE TRIGGER trg_inventory_stock_reservation_events_immutable
BEFORE UPDATE OR DELETE ON inventory_stock_reservation_events
FOR EACH ROW
EXECUTE FUNCTION prevent_inventory_stock_reservation_event_mutation();

CREATE TRIGGER trg_inventory_stock_reservation_events_no_truncate
BEFORE TRUNCATE ON inventory_stock_reservation_events
FOR EACH STATEMENT
EXECUTE FUNCTION prevent_inventory_stock_reservation_event_mutation();

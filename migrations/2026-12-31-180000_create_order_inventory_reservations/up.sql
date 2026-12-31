CREATE TABLE order_reservation_attempts (
    order_id UUID PRIMARY KEY REFERENCES orders(id) ON DELETE CASCADE,
    warehouse_code VARCHAR(32) NOT NULL,
    status VARCHAR(20) NOT NULL DEFAULT 'pending',
    reservation_expires_at TIMESTAMPTZ NOT NULL,
    attempt_count INTEGER NOT NULL DEFAULT 0,
    last_error TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT ck_order_reservation_attempts_warehouse_code
        CHECK (warehouse_code = btrim(warehouse_code)
            AND warehouse_code ~ '^[A-Z0-9]+(-[A-Z0-9]+)*$'),
    CONSTRAINT ck_order_reservation_attempts_status
        CHECK (status IN ('pending', 'reserving', 'reserved', 'compensating', 'failed')),
    CONSTRAINT ck_order_reservation_attempts_count CHECK (attempt_count >= 0)
);

CREATE TABLE order_item_reservations (
    order_item_id UUID PRIMARY KEY REFERENCES order_items(id) ON DELETE CASCADE,
    order_id UUID NOT NULL REFERENCES orders(id) ON DELETE CASCADE,
    inventory_item_id UUID,
    reservation_id UUID,
    idempotency_key UUID NOT NULL,
    release_idempotency_key UUID NOT NULL,
    quantity BIGINT NOT NULL,
    status VARCHAR(20) NOT NULL DEFAULT 'pending',
    last_error TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_order_item_reservations_idempotency_key UNIQUE (idempotency_key),
    CONSTRAINT uq_order_item_reservations_release_idempotency_key UNIQUE (release_idempotency_key),
    CONSTRAINT ck_order_item_reservations_quantity CHECK (quantity > 0),
    CONSTRAINT ck_order_item_reservations_status
        CHECK (status IN ('pending', 'reserved', 'release_pending', 'released', 'failed')),
    CONSTRAINT ck_order_item_reservations_pending_id
        CHECK (status <> 'pending' OR reservation_id IS NULL),
    CONSTRAINT ck_order_item_reservations_reserved_id
        CHECK (status NOT IN ('reserved', 'release_pending', 'released') OR reservation_id IS NOT NULL)
);

CREATE INDEX idx_order_reservation_attempts_recovery
    ON order_reservation_attempts (status, updated_at)
    WHERE status IN ('pending', 'reserving', 'compensating');

CREATE INDEX idx_order_item_reservations_order
    ON order_item_reservations (order_id, status);

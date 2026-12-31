ALTER TABLE inventory_items
    ADD COLUMN status VARCHAR(16) NOT NULL DEFAULT 'active',
    ADD COLUMN lifecycle_revision SMALLINT NOT NULL DEFAULT 1,
    ADD CONSTRAINT chk_inventory_items_status
        CHECK (status IN ('active', 'retired')),
    ADD CONSTRAINT chk_inventory_items_lifecycle_revision
        CHECK (lifecycle_revision IN (1, 2)),
    ADD CONSTRAINT chk_inventory_items_retired_revision
        CHECK ((status = 'active' AND lifecycle_revision = 1)
            OR (status = 'retired' AND lifecycle_revision = 2));

CREATE TABLE product_sellable_item_outbox (
    id UUID PRIMARY KEY,
    subject_id UUID NOT NULL,
    subject_revision SMALLINT NOT NULL,
    event_type VARCHAR(64) NOT NULL,
    schema_version SMALLINT NOT NULL,
    payload JSONB NOT NULL,
    occurred_at TIMESTAMPTZ NOT NULL,
    available_at TIMESTAMPTZ NOT NULL,
    attempts INTEGER NOT NULL DEFAULT 0,
    claimed_until TIMESTAMPTZ NULL,
    claim_token UUID NULL,
    delivered_at TIMESTAMPTZ NULL,
    dead_lettered_at TIMESTAMPTZ NULL,
    last_error TEXT NULL,
    CONSTRAINT uq_product_sellable_item_outbox_subject_revision
        UNIQUE (subject_id, subject_revision),
    CONSTRAINT chk_product_sellable_item_outbox_revision
        CHECK (subject_revision IN (1, 2)),
    CONSTRAINT chk_product_sellable_item_outbox_schema_version
        CHECK (schema_version > 0),
    CONSTRAINT chk_product_sellable_item_outbox_attempts
        CHECK (attempts >= 0),
    CONSTRAINT chk_product_sellable_item_outbox_event_type
        CHECK (
            (event_type = 'sellable_item.registered' AND subject_revision = 1)
            OR (event_type = 'sellable_item.retired' AND subject_revision = 2)
        ),
    CONSTRAINT chk_product_sellable_item_outbox_claim
        CHECK ((claimed_until IS NULL) = (claim_token IS NULL)),
    CONSTRAINT chk_product_sellable_item_outbox_terminal
        CHECK (NOT (delivered_at IS NOT NULL AND dead_lettered_at IS NOT NULL)),
    CONSTRAINT chk_product_sellable_item_outbox_not_claimed_terminal
        CHECK ((delivered_at IS NULL AND dead_lettered_at IS NULL)
            OR (claimed_until IS NULL AND claim_token IS NULL))
);

CREATE INDEX idx_product_sellable_item_outbox_pending
    ON product_sellable_item_outbox (available_at, occurred_at, id)
    WHERE delivered_at IS NULL AND dead_lettered_at IS NULL;

CREATE TABLE inventory_lifecycle_inbox (
    event_id UUID PRIMARY KEY,
    subject_id UUID NOT NULL,
    subject_revision SMALLINT NOT NULL,
    event_type VARCHAR(64) NOT NULL,
    received_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT chk_inventory_lifecycle_inbox_revision
        CHECK (subject_revision IN (1, 2)),
    CONSTRAINT chk_inventory_lifecycle_inbox_event_type
        CHECK (
            (event_type = 'sellable_item.registered' AND subject_revision = 1)
            OR (event_type = 'sellable_item.retired' AND subject_revision = 2)
        )
);

CREATE FUNCTION prevent_inventory_item_reactivation()
RETURNS TRIGGER
LANGUAGE plpgsql
AS $$
BEGIN
    IF NEW.lifecycle_revision < OLD.lifecycle_revision
       OR (OLD.status = 'retired' AND NEW.status <> 'retired') THEN
        RAISE EXCEPTION 'Inventory item lifecycle cannot move backwards'
            USING ERRCODE = 'check_violation';
    END IF;
    RETURN NEW;
END;
$$;

CREATE TRIGGER trg_inventory_items_monotonic_lifecycle
BEFORE UPDATE ON inventory_items
FOR EACH ROW
EXECUTE FUNCTION prevent_inventory_item_reactivation();

CREATE FUNCTION prevent_product_outbox_payload_mutation()
RETURNS TRIGGER
LANGUAGE plpgsql
AS $$
BEGIN
    IF ROW(NEW.id, NEW.subject_id, NEW.subject_revision, NEW.event_type,
           NEW.schema_version, NEW.payload, NEW.occurred_at)
       IS DISTINCT FROM
       ROW(OLD.id, OLD.subject_id, OLD.subject_revision, OLD.event_type,
           OLD.schema_version, OLD.payload, OLD.occurred_at) THEN
        RAISE EXCEPTION 'Product lifecycle outbox event facts are immutable'
            USING ERRCODE = 'check_violation';
    END IF;
    RETURN NEW;
END;
$$;

CREATE TRIGGER trg_product_sellable_item_outbox_immutable
BEFORE UPDATE ON product_sellable_item_outbox
FOR EACH ROW
EXECUTE FUNCTION prevent_product_outbox_payload_mutation();

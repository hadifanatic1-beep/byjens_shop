-- ProductType axis configuration versions (Phase B).
--
-- A version is an immutable-after-sealing snapshot of a product
-- type's variant axes. The product type's current pointer
-- (product_types.current_axis_config_version_id) is authoritative
-- and may only reference a sealed version owned by that type.
-- Axis rows reference product_type_attributes links through a
-- composite FK, so a linked attribute referenced by any version
-- (draft, sealed, or historical) can never be detached.

CREATE TABLE product_type_axis_config_versions (
    id UUID PRIMARY KEY,

    product_type_id UUID NOT NULL,
    version_no INTEGER NOT NULL,

    status VARCHAR(20) NOT NULL,

    created_at TIMESTAMPTZ NOT NULL,
    sealed_at TIMESTAMPTZ NULL,

    CONSTRAINT fk_product_type_axis_config_versions_product_type
        FOREIGN KEY (product_type_id)
        REFERENCES product_types (id)
        ON DELETE RESTRICT,

    CONSTRAINT uq_product_type_axis_config_versions_number
        UNIQUE (product_type_id, version_no),

    -- Composite unique targeted by the axes FK and by the
    -- current-pointer FK on product_types.
    CONSTRAINT uq_product_type_axis_config_versions_type_id
        UNIQUE (product_type_id, id),

    CONSTRAINT ck_product_type_axis_config_versions_number
        CHECK (version_no > 0),

    CONSTRAINT ck_product_type_axis_config_versions_status
        CHECK (status IN ('draft', 'sealed')),

    CONSTRAINT ck_product_type_axis_config_versions_sealed_at
        CHECK (
            (status = 'draft' AND sealed_at IS NULL)
            OR (status = 'sealed' AND sealed_at IS NOT NULL)
        ),

    CONSTRAINT ck_product_type_axis_config_versions_timestamps
        CHECK (sealed_at IS NULL OR sealed_at >= created_at)
);

-- At most one editable draft per product type.
CREATE UNIQUE INDEX uq_product_type_axis_config_versions_one_draft
    ON product_type_axis_config_versions (product_type_id)
    WHERE status = 'draft';

CREATE TABLE product_type_axis_config_version_axes (
    product_type_id UUID NOT NULL,
    axis_config_version_id UUID NOT NULL,
    attribute_id UUID NOT NULL,

    sort_order INTEGER NOT NULL,

    CONSTRAINT product_type_axis_config_version_axes_pkey
        PRIMARY KEY (axis_config_version_id, attribute_id),

    CONSTRAINT uq_product_type_axis_config_version_axes_sort_order
        UNIQUE (axis_config_version_id, sort_order),

    CONSTRAINT ck_product_type_axis_config_version_axes_sort_order
        CHECK (sort_order > 0),

    -- The version must belong to the axis row's product type.
    CONSTRAINT fk_product_type_axis_config_version_axes_version
        FOREIGN KEY (product_type_id, axis_config_version_id)
        REFERENCES product_type_axis_config_versions (product_type_id, id)
        ON DELETE RESTRICT,

    -- The axis must be a link of the same product type. RESTRICT
    -- makes referenced links historical: they can never be
    -- detached while any version references them.
    CONSTRAINT fk_product_type_axis_config_version_axes_link
        FOREIGN KEY (product_type_id, attribute_id)
        REFERENCES product_type_attributes (product_type_id, attribute_id)
        ON DELETE RESTRICT
);

CREATE INDEX idx_product_type_axis_config_version_axes_attribute_id
    ON product_type_axis_config_version_axes (attribute_id);

-- Current pointer (nullable: a type that has never sealed a
-- version has no current configuration yet).
ALTER TABLE product_types
    ADD COLUMN current_axis_config_version_id UUID NULL;

-- Backfill: every existing product type gets a sealed version 1
-- derived from its current is_variant_axis links (possibly
-- empty), and the pointer is set to it.
INSERT INTO product_type_axis_config_versions
    (id, product_type_id, version_no, status, created_at, sealed_at)
SELECT gen_random_uuid(), id, 1, 'sealed', now(), now()
FROM product_types;

INSERT INTO product_type_axis_config_version_axes
    (product_type_id, axis_config_version_id, attribute_id, sort_order)
SELECT
    link.product_type_id,
    version.id,
    link.attribute_id,
    ROW_NUMBER() OVER (
        PARTITION BY link.product_type_id
        ORDER BY link.created_at ASC, link.attribute_id ASC
    )::INTEGER
FROM product_type_attributes link
JOIN product_type_axis_config_versions version
    ON version.product_type_id = link.product_type_id
    AND version.version_no = 1
WHERE link.is_variant_axis;

UPDATE product_types product_type
SET current_axis_config_version_id = version.id
FROM product_type_axis_config_versions version
WHERE version.product_type_id = product_type.id
    AND version.version_no = 1;

-- The pointer must reference a version owned by the same type.
-- DEFERRABLE so a type and its first version can be created in
-- one transaction.
ALTER TABLE product_types
    ADD CONSTRAINT fk_product_types_current_axis_config_version
        FOREIGN KEY (id, current_axis_config_version_id)
        REFERENCES product_type_axis_config_versions (product_type_id, id)
        ON DELETE RESTRICT
        DEFERRABLE INITIALLY DEFERRED;

CREATE INDEX idx_product_types_current_axis_config_version_id
    ON product_types (current_axis_config_version_id);

-- Sealed versions are immutable: the only legal update to a
-- version row is draft -> sealed (setting sealed_at), and sealed
-- rows can never be deleted. Created last so the backfill above
-- can populate sealed v1 rows.
CREATE OR REPLACE FUNCTION reject_axis_config_version_mutation()
RETURNS trigger
LANGUAGE plpgsql
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        IF OLD.status = 'sealed' THEN
            RAISE EXCEPTION 'sealed axis config version % is immutable', OLD.id
                USING ERRCODE = 'raise_exception';
        END IF;
        RETURN OLD;
    END IF;

    IF OLD.status = 'sealed' THEN
        RAISE EXCEPTION 'sealed axis config version % is immutable', OLD.id
            USING ERRCODE = 'raise_exception';
    END IF;

    IF NEW.id IS DISTINCT FROM OLD.id
        OR NEW.product_type_id IS DISTINCT FROM OLD.product_type_id
        OR NEW.version_no IS DISTINCT FROM OLD.version_no
        OR NEW.created_at IS DISTINCT FROM OLD.created_at THEN
        RAISE EXCEPTION 'axis config version identity is immutable'
            USING ERRCODE = 'raise_exception';
    END IF;

    IF NOT (OLD.status = 'draft' AND NEW.status = 'sealed') THEN
        RAISE EXCEPTION 'only sealing may update an axis config version row'
            USING ERRCODE = 'raise_exception';
    END IF;

    RETURN NEW;
END;
$$;

CREATE TRIGGER trg_product_type_axis_config_versions_immutable
    BEFORE UPDATE OR DELETE
    ON product_type_axis_config_versions
    FOR EACH ROW
    EXECUTE FUNCTION reject_axis_config_version_mutation();

-- Axes of a sealed version are immutable, including deletes.
CREATE OR REPLACE FUNCTION reject_sealed_axis_config_axis_change()
RETURNS trigger
LANGUAGE plpgsql
AS $$
DECLARE
    version_status VARCHAR(20);
BEGIN
    SELECT status INTO version_status
    FROM product_type_axis_config_versions
    WHERE id = COALESCE(NEW.axis_config_version_id, OLD.axis_config_version_id);

    IF version_status = 'sealed' THEN
        RAISE EXCEPTION 'axes of sealed axis config version % are immutable',
            COALESCE(NEW.axis_config_version_id, OLD.axis_config_version_id)
            USING ERRCODE = 'raise_exception';
    END IF;

    RETURN COALESCE(NEW, OLD);
END;
$$;

CREATE TRIGGER trg_product_type_axis_config_version_axes_immutable_if_sealed
    BEFORE INSERT OR UPDATE OR DELETE
    ON product_type_axis_config_version_axes
    FOR EACH ROW
    EXECUTE FUNCTION reject_sealed_axis_config_axis_change();

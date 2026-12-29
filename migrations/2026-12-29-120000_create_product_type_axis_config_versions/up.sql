-- ProductType axis configuration versions (Phase B).
--
-- A version is an immutable-after-sealing snapshot of a product
-- type's variant axes. The product type's current pointer
-- (product_types.current_axis_config_version_id) is authoritative
-- and may only reference a sealed version owned by that type.
-- Axis rows reference product_type_attributes links through a
-- composite FK, so a linked attribute referenced by any version
-- (draft, sealed, or historical) can never be detached.

-- Legacy validation (runs before any DDL): the backfill below
-- copies every existing is_variant_axis link into a sealed v1,
-- so each such link must already satisfy the sealing rules —
-- the attribute exists, is Active, is Select, and has at least
-- one active option. Legacy rows come from draft product types
-- that predate these rules. If any link violates them the whole
-- migration aborts here with the offending product_type_id /
-- attribute_id pairs: diesel_migrations runs each migration in
-- one transaction, so nothing is created or backfilled and no
-- invalid axis is silently discarded or reinterpreted. Fix the
-- listed attributes (activate them, make them select, or give
-- them an active option) — or unset their is_variant_axis link
-- if they should not be axes — and re-run the migration.
DO $$
DECLARE
    violation_count INTEGER;
    violations TEXT;
BEGIN
    WITH invalid AS (
        SELECT
            link.product_type_id,
            link.attribute_id,
            CASE
                WHEN attribute.id IS NULL THEN
                    'attribute does not exist'
                WHEN attribute.status <> 'active' THEN
                    'attribute is not active (status=' || attribute.status || ')'
                WHEN attribute.data_type <> 'select' THEN
                    'attribute is not select (data_type=' || attribute.data_type || ')'
                WHEN NOT EXISTS (
                    SELECT 1
                    FROM attribute_options option
                    WHERE option.attribute_id = link.attribute_id
                      AND option.is_active
                ) THEN
                    'attribute has no active option'
            END AS reason
        FROM product_type_attributes link
        LEFT JOIN attributes attribute ON attribute.id = link.attribute_id
        WHERE link.is_variant_axis
    )
    SELECT
        (SELECT count(*)::INTEGER FROM invalid WHERE reason IS NOT NULL),
        (
            SELECT string_agg(
                format('product_type_id=%s attribute_id=%s (%s)',
                       product_type_id, attribute_id, reason),
                '; '
                ORDER BY product_type_id, attribute_id
            )
            FROM (
                SELECT *
                FROM invalid
                WHERE reason IS NOT NULL
                ORDER BY product_type_id, attribute_id
                LIMIT 25
            ) listed
        )
    INTO violation_count, violations;

    -- Rows satisfying every rule carry reason = NULL and pass.
    IF violation_count > 0 THEN
        RAISE EXCEPTION
            'invalid legacy axis links (%): %',
            violation_count, violations
            USING ERRCODE = '23514';
    END IF;
END $$;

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

-- Current-pointer invariant (hardening): the composite FK above
-- guarantees the pointer references a version of the same
-- product type, but not that the version is Sealed. These two
-- DEFERRABLE INITIALLY DEFERRED constraint triggers close that
-- gap at commit time, on both sides of the relationship:
--
-- * trg_product_types_current_pointer_sealed (on product_types):
--   whenever a type's pointer is set, the referenced version
--   must be sealed at commit.
-- * trg_product_type_axis_config_versions_pointer_target (on
--   versions): whenever a version's status/identity changes,
--   no product type may point at it unless it is sealed.
--
-- Deferred (commit-time) evaluation is what makes the atomic
-- seal-and-publish transaction work in either statement order:
-- within one transaction the version UPDATE and the pointer
-- UPDATE both become visible before either check runs.
--
-- Concurrency safety: neither check takes row locks beyond
-- those the writing transaction already holds. The only
-- transitions that could break the invariant are (a) pointing
-- at a draft and (b) unsealing a pointed-at version. (a) is
-- evaluated against the latest committed status at commit: a
-- concurrent seal either committed first (visible, sealed,
-- allowed — and sealing is irreversible, so the invariant
-- still holds) or not (draft, rejected — safe). (b) is doubly
-- impossible: the immutability trigger above rejects any
-- sealed -> draft change immediately, and any status update
-- holds the version row lock until commit, so the check sees
-- this transaction's final status. No new lock acquisition
-- means no new deadlock surface and the established lock order
-- (product type -> version -> attributes) is preserved.
CREATE OR REPLACE FUNCTION check_axis_config_current_pointer_sealed()
RETURNS trigger
LANGUAGE plpgsql
AS $$
DECLARE
    final_pointer UUID;
    version_status VARCHAR(20);
BEGIN
    -- Deferred triggers run at commit, so NEW is the row as of
    -- this UPDATE event, not necessarily the final persisted
    -- state: the same transaction may later clear or replace
    -- the pointer. Re-read the current row by id and validate
    -- the pointer that will actually persist.
    SELECT product_types.current_axis_config_version_id
    INTO final_pointer
    FROM product_types
    WHERE product_types.id = NEW.id;

    -- The type row was deleted later in this transaction:
    -- nothing remains to validate.
    IF NOT FOUND THEN
        RETURN NEW;
    END IF;

    IF final_pointer IS NULL THEN
        RETURN NEW;
    END IF;

    SELECT versions.status INTO version_status
    FROM product_type_axis_config_versions versions
    WHERE versions.product_type_id = NEW.id
      AND versions.id = final_pointer;

    -- No row: the deferred composite FK reports the missing
    -- same-type version; this trigger only judges sealed-ness.
    IF version_status IS NULL THEN
        RETURN NEW;
    END IF;

    IF version_status <> 'sealed' THEN
        RAISE EXCEPTION
            'current axis config version % of product type % is not sealed (status %)',
            final_pointer, NEW.id, version_status
            USING ERRCODE = '23514',
                  CONSTRAINT = 'fk_product_types_current_axis_config_version_sealed';
    END IF;

    RETURN NEW;
END;
$$;

CREATE CONSTRAINT TRIGGER trg_product_types_current_pointer_sealed
    AFTER INSERT OR UPDATE OF id, current_axis_config_version_id
    ON product_types
    DEFERRABLE INITIALLY DEFERRED
    FOR EACH ROW
    EXECUTE FUNCTION check_axis_config_current_pointer_sealed();

CREATE OR REPLACE FUNCTION check_axis_config_version_pointer_target()
RETURNS trigger
LANGUAGE plpgsql
AS $$
DECLARE
    pointing_type_count INTEGER;
BEGIN
    IF NEW.status = 'sealed' THEN
        RETURN NEW;
    END IF;

    SELECT count(*) INTO pointing_type_count
    FROM product_types
    WHERE product_types.current_axis_config_version_id = NEW.id
      AND product_types.id = NEW.product_type_id;

    IF pointing_type_count > 0 THEN
        RAISE EXCEPTION
            'axis config version % is referenced as current but has status %',
            NEW.id, NEW.status
            USING ERRCODE = '23514',
                  CONSTRAINT = 'fk_product_type_axis_config_versions_current_pointer_sealed';
    END IF;

    RETURN NEW;
END;
$$;

CREATE CONSTRAINT TRIGGER trg_product_type_axis_config_versions_pointer_target
    AFTER UPDATE OF id, product_type_id, status
    ON product_type_axis_config_versions
    DEFERRABLE INITIALLY DEFERRED
    FOR EACH ROW
    EXECUTE FUNCTION check_axis_config_version_pointer_target();

-- Phase C: bind every product to the exact sealed axis
-- configuration version of its product type that was current
-- when the product was created.
--
-- products.axis_config_version_id is a historical, immutable
-- reference: it is selected once at creation (under the product
-- type row lock that publication also takes) and never changes
-- when the product type publishes a newer version.

-- Legacy validation (runs before any DDL): the backfill below
-- copies each product's product type's current axis config
-- version, so every existing product's type must have a valid
-- current sealed version. If any type is missing its pointer, or
-- its pointer does not resolve to a sealed version of that same
-- type, the whole migration aborts here and names the affected
-- rows: diesel_migrations runs each migration in one
-- transaction, so nothing is added or backfilled. There is no
-- legitimate way to fabricate a version for such a type — fix
-- the listed data (seal and publish a version for the type, or
-- remove the products that reference it) and re-run the
-- migration.
DO $$
DECLARE
    violation_count INTEGER;
    violations TEXT;
BEGIN
    WITH invalid AS (
        SELECT
            product_type.id AS product_type_id,
            product_type.current_axis_config_version_id AS current_version_id,
            CASE
                WHEN product_type.current_axis_config_version_id IS NULL THEN
                    'product type has no current axis config version'
                WHEN version.id IS NULL THEN
                    'current axis config version does not exist'
                ELSE
                    'current axis config version is not sealed (status=' || version.status || ')'
            END AS reason
        FROM product_types product_type
        LEFT JOIN product_type_axis_config_versions version
            ON version.id = product_type.current_axis_config_version_id
            AND version.product_type_id = product_type.id
        WHERE EXISTS (
            SELECT 1 FROM products product
            WHERE product.product_type_id = product_type.id
        )
          AND (
              product_type.current_axis_config_version_id IS NULL
              OR version.id IS NULL
              OR version.status <> 'sealed'
          )
    )
    SELECT
        (SELECT count(*)::INTEGER FROM invalid),
        (
            SELECT string_agg(
                format('product_type_id=%s current_version_id=%s (%s)',
                       product_type_id, current_version_id, reason),
                '; '
                ORDER BY product_type_id
            )
            FROM (
                SELECT *
                FROM invalid
                ORDER BY product_type_id
                LIMIT 25
            ) listed
        )
    INTO violation_count, violations;

    IF violation_count > 0 THEN
        RAISE EXCEPTION
            'product types with products lack a current sealed axis config version (%): %',
            violation_count, violations
            USING ERRCODE = '23514';
    END IF;
END $$;

ALTER TABLE products
    ADD COLUMN axis_config_version_id UUID NULL;

-- Backfill: every existing product binds to its product type's
-- current sealed version. The legacy validation above guarantees
-- every product's type has a resolvable sealed current version.
UPDATE products product
SET axis_config_version_id = product_type.current_axis_config_version_id
FROM product_types product_type
WHERE product_type.id = product.product_type_id;

ALTER TABLE products
    ALTER COLUMN axis_config_version_id SET NOT NULL;

-- Composite FK: the referenced version must belong to the
-- product's own product type (uq_product_type_axis_config_versions_type_id
-- is the composite unique (product_type_id, id) from Phase B).
-- RESTRICT (the default) makes referenced versions permanently
-- undeletable history: sealed versions are already immutable and
-- undeletable via the Phase B trigger, and this FK blocks deleting
-- any version a product still binds to, draft included.
ALTER TABLE products
    ADD CONSTRAINT fk_products_axis_config_version
        FOREIGN KEY (product_type_id, axis_config_version_id)
        REFERENCES product_type_axis_config_versions (product_type_id, id)
        ON DELETE RESTRICT;

CREATE INDEX idx_products_axis_config_version_id
    ON products (axis_config_version_id);

-- Database-level protection against binding a product to an
-- unsealed (draft) version. The composite FK above enforces
-- same-product-type membership; this constraint trigger enforces
-- sealed-ness at COMMIT time, mirroring the Phase B pointer
-- trigger (trg_product_types_current_pointer_sealed):
--
-- * trg_products_axis_config_version_sealed (on products): the
--   version a product binds to must be sealed at commit.
--
-- Deferred (commit-time) evaluation keeps future atomic
-- create-product-and-seal flows valid in either statement order,
-- and because no UPDATE path writes axis_config_version_id the
-- binding is immutable in practice as well.
--
-- Concurrency safety: sealing is irreversible (Phase B
-- immutability trigger), so a concurrent seal either committed
-- before this commit (visible, sealed, allowed) or has not
-- (draft, rejected, safe). No new lock is taken: the deferred
-- check only reads, so the established lock order (product type
-- -> product -> attribute) and the deadlock surface are unchanged.
CREATE OR REPLACE FUNCTION check_product_axis_config_version_sealed()
RETURNS trigger
LANGUAGE plpgsql
AS $$
DECLARE
    version_status VARCHAR(20);
BEGIN
    SELECT versions.status INTO version_status
    FROM product_type_axis_config_versions versions
    WHERE versions.product_type_id = NEW.product_type_id
      AND versions.id = NEW.axis_config_version_id;

    -- No row: the composite FK reports the missing
    -- same-product-type version; this trigger only judges
    -- sealed-ness.
    IF version_status IS NULL THEN
        RETURN NEW;
    END IF;

    IF version_status <> 'sealed' THEN
        RAISE EXCEPTION
            'axis config version % bound to product % is not sealed (status %)',
            NEW.axis_config_version_id, NEW.id, version_status
            USING ERRCODE = '23514',
                  CONSTRAINT = 'fk_products_axis_config_version_sealed';
    END IF;

    RETURN NEW;
END;
$$;

CREATE CONSTRAINT TRIGGER trg_products_axis_config_version_sealed
    AFTER INSERT OR UPDATE OF product_type_id, axis_config_version_id
    ON products
    DEFERRABLE INITIALLY DEFERRED
    FOR EACH ROW
    EXECUTE FUNCTION check_product_axis_config_version_sealed();

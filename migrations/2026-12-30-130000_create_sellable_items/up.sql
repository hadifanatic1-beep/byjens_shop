-- Sellable items: the stable purchasable identity owned by a
-- product. A Simple product (one without variants) owns exactly
-- one product-level item; a Variable product owns no
-- product-level item and each of its ProductVariants owns
-- exactly one variant-level item. Mode stays derived from the
-- existence of product_variants rows — there is no mode column.
--
-- Ownership is stored on the item row itself (product_id XOR
-- product_variant_id, both nullable, enforced by a CHECK), so an
-- item can never be shared between owners and a variant-level
-- item can never also be another product's product-level item:
-- cross-product sharing is structurally impossible. The partial
-- unique indexes additionally give each owner at most one item.
-- Deleting an owner cascades to its item; deleting a product
-- cascades to its variants and therefore to their items.
--
-- The cardinality across products / product_variants /
-- sellable_items cannot be expressed with plain constraints, so
-- a deferred constraint trigger validates the final state of
-- every affected product at COMMIT (mirroring the Phase B/C
-- pointer triggers): intermediate states inside a multi-step
-- transaction (create the product, then its item; delete the
-- product-level item while the first variant is inserted) are
-- legal as long as the committed state satisfies the invariant.
-- Triggers sit on all three tables so changes in either
-- direction (product/variant rows appearing, disappearing, or
-- moving; item rows appearing, disappearing, or changing owner)
-- are validated.
--
-- Backfill: every existing Simple product receives one
-- product-level item and every existing variant one
-- variant-level item, timestamped with the owner's creation
-- time. No existing identity is replaced (no sellable item
-- existed before this migration) and no product or variant row
-- is modified or removed.

CREATE TABLE sellable_items (
    id UUID PRIMARY KEY,

    product_id UUID NULL,
    product_variant_id UUID NULL,

    created_at TIMESTAMPTZ NOT NULL,

    CONSTRAINT fk_sellable_items_product
        FOREIGN KEY (product_id)
        REFERENCES products (id)
        ON DELETE CASCADE,

    CONSTRAINT fk_sellable_items_product_variant
        FOREIGN KEY (product_variant_id)
        REFERENCES product_variants (id)
        ON DELETE CASCADE,

    -- Exactly one owner: product-level XOR variant-level.
    CONSTRAINT ck_sellable_items_exactly_one_owner
        CHECK ((product_id IS NULL) <> (product_variant_id IS NULL))
);

-- At most one item per owner. These partial unique indexes also
-- serve owner lookups.
CREATE UNIQUE INDEX uq_sellable_items_product_owner
    ON sellable_items (product_id)
    WHERE product_id IS NOT NULL;

CREATE UNIQUE INDEX uq_sellable_items_variant_owner
    ON sellable_items (product_variant_id)
    WHERE product_variant_id IS NOT NULL;

-- Backfill (see header): Simple products first, then variants.
INSERT INTO sellable_items (id, product_id, product_variant_id, created_at)
SELECT gen_random_uuid(), product.id, NULL, product.created_at
FROM products product
WHERE NOT EXISTS (
    SELECT 1
    FROM product_variants variant
    WHERE variant.product_id = product.id
);

INSERT INTO sellable_items (id, product_id, product_variant_id, created_at)
SELECT gen_random_uuid(), NULL, variant.id, variant.created_at
FROM product_variants variant;

CREATE OR REPLACE FUNCTION validate_product_sellable_item_cardinality(
    target_product_id UUID
)
RETURNS void
LANGUAGE plpgsql
AS $$
DECLARE
    variant_count BIGINT;
    product_level_count BIGINT;
    variants_without_item BIGINT;
BEGIN
    IF target_product_id IS NULL THEN
        RETURN;
    END IF;

    -- The product row itself is gone: it was deleted in this
    -- transaction and its sellable items (product-level and, via
    -- the variants, variant-level) cascade with it. Nothing
    -- remains to validate.
    IF NOT EXISTS (SELECT 1 FROM products WHERE id = target_product_id) THEN
        RETURN;
    END IF;

    SELECT count(*) INTO variant_count
    FROM product_variants
    WHERE product_id = target_product_id;

    SELECT count(*) INTO product_level_count
    FROM sellable_items
    WHERE product_id = target_product_id;

    IF variant_count > 0 THEN
        -- Variable product: no parent-level item at all.
        IF product_level_count <> 0 THEN
            RAISE EXCEPTION
                'variable product % must not have a product-level sellable item (found %)',
                target_product_id, product_level_count
                USING ERRCODE = '23514',
                      CONSTRAINT = 'ck_sellable_items_cardinality';
        END IF;

        -- Every variant exactly one item. Duplicates are already
        -- impossible (uq_sellable_items_variant_owner); only a
        -- missing item can violate the invariant here.
        SELECT count(*) INTO variants_without_item
        FROM product_variants variant
        WHERE variant.product_id = target_product_id
          AND NOT EXISTS (
              SELECT 1
              FROM sellable_items item
              WHERE item.product_variant_id = variant.id
          );

        IF variants_without_item > 0 THEN
            RAISE EXCEPTION
                '% variant(s) of product % have no sellable item',
                variants_without_item, target_product_id
                USING ERRCODE = '23514',
                      CONSTRAINT = 'ck_sellable_items_cardinality';
        END IF;
    ELSIF product_level_count <> 1 THEN
        -- Simple product: exactly one product-level item.
        RAISE EXCEPTION
            'simple product % must have exactly one product-level sellable item (found %)',
            target_product_id, product_level_count
            USING ERRCODE = '23514',
                  CONSTRAINT = 'ck_sellable_items_cardinality';
    END IF;
END;
$$;

CREATE OR REPLACE FUNCTION check_products_sellable_item_cardinality()
RETURNS trigger
LANGUAGE plpgsql
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        PERFORM validate_product_sellable_item_cardinality(OLD.id);
        RETURN OLD;
    END IF;

    PERFORM validate_product_sellable_item_cardinality(NEW.id);
    RETURN NEW;
END;
$$;

CREATE OR REPLACE FUNCTION check_product_variants_sellable_item_cardinality()
RETURNS trigger
LANGUAGE plpgsql
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        PERFORM validate_product_sellable_item_cardinality(OLD.product_id);
        RETURN OLD;
    ELSIF TG_OP = 'UPDATE' THEN
        -- A variant never moves between products in the
        -- application, but if its product_id changes both the
        -- old and the new product must be revalidated.
        PERFORM validate_product_sellable_item_cardinality(OLD.product_id);
        PERFORM validate_product_sellable_item_cardinality(NEW.product_id);
        RETURN NEW;
    END IF;

    PERFORM validate_product_sellable_item_cardinality(NEW.product_id);
    RETURN NEW;
END;
$$;

CREATE OR REPLACE FUNCTION check_sellable_item_cardinality()
RETURNS trigger
LANGUAGE plpgsql
AS $$
DECLARE
    owner_product_id UUID;
BEGIN
    IF TG_OP <> 'DELETE' THEN
        IF NEW.product_id IS NOT NULL THEN
            PERFORM validate_product_sellable_item_cardinality(NEW.product_id);
        ELSIF NEW.product_variant_id IS NOT NULL THEN
            -- The variant row may already be deleted by this
            -- transaction (its own delete trigger validates its
            -- product); a missing row resolves to NULL, which
            -- the validator ignores.
            SELECT product_id INTO owner_product_id
            FROM product_variants
            WHERE id = NEW.product_variant_id;
            PERFORM validate_product_sellable_item_cardinality(owner_product_id);
        END IF;
    END IF;

    IF TG_OP <> 'INSERT' THEN
        IF OLD.product_id IS NOT NULL THEN
            PERFORM validate_product_sellable_item_cardinality(OLD.product_id);
        ELSIF OLD.product_variant_id IS NOT NULL THEN
            SELECT product_id INTO owner_product_id
            FROM product_variants
            WHERE id = OLD.product_variant_id;
            PERFORM validate_product_sellable_item_cardinality(owner_product_id);
        END IF;
    END IF;

    IF TG_OP = 'DELETE' THEN
        RETURN OLD;
    END IF;

    RETURN NEW;
END;
$$;

CREATE CONSTRAINT TRIGGER trg_products_sellable_item_cardinality
    AFTER INSERT OR UPDATE OR DELETE
    ON products
    DEFERRABLE INITIALLY DEFERRED
    FOR EACH ROW
    EXECUTE FUNCTION check_products_sellable_item_cardinality();

CREATE CONSTRAINT TRIGGER trg_product_variants_sellable_item_cardinality
    AFTER INSERT OR UPDATE OR DELETE
    ON product_variants
    DEFERRABLE INITIALLY DEFERRED
    FOR EACH ROW
    EXECUTE FUNCTION check_product_variants_sellable_item_cardinality();

CREATE CONSTRAINT TRIGGER trg_sellable_items_cardinality
    AFTER INSERT OR UPDATE OR DELETE
    ON sellable_items
    DEFERRABLE INITIALLY DEFERRED
    FOR EACH ROW
    EXECUTE FUNCTION check_sellable_item_cardinality();

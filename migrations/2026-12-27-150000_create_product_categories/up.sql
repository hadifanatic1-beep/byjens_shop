-- Product–Category many-to-many membership (Phase C).
-- A product may belong to several categories; membership is exact
-- (no inheritance from parent categories). The junction replaces
-- the single nullable products.category_id column: existing
-- associations are preserved by the backfill below, then the old
-- column (and its FK + index) is dropped.
CREATE TABLE product_categories (
    product_id UUID NOT NULL,
    category_id UUID NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),

    CONSTRAINT product_categories_pkey
        PRIMARY KEY (product_id, category_id),

    CONSTRAINT fk_product_categories_product
        FOREIGN KEY (product_id)
        REFERENCES products (id)
        ON DELETE CASCADE,

    -- Deleting a category removes its memberships but keeps the
    -- products (the same outcome the old ON DELETE SET NULL had).
    CONSTRAINT fk_product_categories_category
        FOREIGN KEY (category_id)
        REFERENCES categories (id)
        ON DELETE CASCADE
);

CREATE INDEX idx_product_categories_category_id
    ON product_categories (category_id);

-- Preserve every existing product→category association.
INSERT INTO product_categories (product_id, category_id, created_at)
SELECT id, category_id, created_at
FROM products
WHERE category_id IS NOT NULL;

ALTER TABLE products DROP COLUMN category_id;

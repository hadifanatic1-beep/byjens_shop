-- Restore the single nullable products.category_id column.
-- Products with several memberships keep only their earliest one;
-- the additional memberships are lost on downgrade (inherent to
-- the old single-category model).
ALTER TABLE products
    ADD COLUMN category_id UUID NULL,
    ADD CONSTRAINT fk_products_category
        FOREIGN KEY (category_id)
        REFERENCES categories (id)
        ON DELETE SET NULL;

CREATE INDEX idx_products_category_id
    ON products (category_id);

UPDATE products p
SET category_id = e.category_id
FROM (
    SELECT DISTINCT ON (product_id) product_id, category_id
    FROM product_categories
    ORDER BY product_id, created_at, category_id
) e
WHERE p.id = e.product_id;

DROP TABLE product_categories;

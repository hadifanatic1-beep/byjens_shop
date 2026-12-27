DROP INDEX idx_categories_product_type_id;

ALTER TABLE categories
    DROP CONSTRAINT fk_categories_product_type;

ALTER TABLE categories
    DROP COLUMN product_type_id;

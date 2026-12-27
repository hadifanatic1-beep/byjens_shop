DROP INDEX idx_products_product_type_id;

ALTER TABLE products
    DROP CONSTRAINT fk_products_product_type;

ALTER TABLE products
    DROP COLUMN product_type_id;

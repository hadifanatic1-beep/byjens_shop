DROP TABLE product_images;

DROP INDEX idx_products_category_id;

ALTER TABLE products
    DROP CONSTRAINT ck_products_stock_quantity,
    DROP CONSTRAINT ck_products_currency,
    DROP CONSTRAINT ck_products_price_minor,
    DROP CONSTRAINT fk_products_category,
    DROP COLUMN stock_quantity,
    DROP COLUMN currency,
    DROP COLUMN price_minor,
    DROP COLUMN category_id;

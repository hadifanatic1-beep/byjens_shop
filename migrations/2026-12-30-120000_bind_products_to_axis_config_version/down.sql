DROP TRIGGER trg_products_axis_config_version_sealed ON products;

DROP FUNCTION check_product_axis_config_version_sealed();

DROP INDEX idx_products_axis_config_version_id;

ALTER TABLE products
    DROP CONSTRAINT fk_products_axis_config_version;

ALTER TABLE products
    DROP COLUMN axis_config_version_id;

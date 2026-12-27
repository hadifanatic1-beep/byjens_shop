ALTER TABLE products
    ADD COLUMN product_type_id UUID NOT NULL;

ALTER TABLE products
    ADD CONSTRAINT fk_products_product_type
        FOREIGN KEY (product_type_id)
        REFERENCES product_types (id)
        ON DELETE RESTRICT;

CREATE INDEX idx_products_product_type_id ON products (product_type_id);

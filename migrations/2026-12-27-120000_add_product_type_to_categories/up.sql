ALTER TABLE categories
    ADD COLUMN product_type_id UUID;

ALTER TABLE categories
    ADD CONSTRAINT fk_categories_product_type
        FOREIGN KEY (product_type_id)
        REFERENCES product_types (id)
        ON DELETE SET NULL;

CREATE INDEX idx_categories_product_type_id ON categories (product_type_id);

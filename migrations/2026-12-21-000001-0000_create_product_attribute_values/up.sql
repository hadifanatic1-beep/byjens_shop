-- Your SQL goes here

-- Allows the composite foreign key below to guarantee that an option
-- referenced by a product attribute value belongs to its attribute.
ALTER TABLE attribute_options
ADD CONSTRAINT uq_attribute_options_attribute_id
    UNIQUE (attribute_id, id);

CREATE TABLE product_attribute_values (
    product_id UUID NOT NULL,
    attribute_id UUID NOT NULL,

    option_id UUID NULL,
    value TEXT NULL,

    CONSTRAINT pk_product_attribute_values
        PRIMARY KEY (product_id, attribute_id),

    CONSTRAINT fk_product_attribute_values_product
        FOREIGN KEY (product_id)
        REFERENCES products (id)
        ON DELETE CASCADE,

    CONSTRAINT fk_product_attribute_values_attribute
        FOREIGN KEY (attribute_id)
        REFERENCES attributes (id)
        ON DELETE RESTRICT,

    CONSTRAINT fk_product_attribute_values_option_attribute
        FOREIGN KEY (attribute_id, option_id)
        REFERENCES attribute_options (attribute_id, id)
        ON DELETE RESTRICT,

    CONSTRAINT ck_product_attribute_values_value_source
        CHECK ((option_id IS NULL) <> (value IS NULL)),

    CONSTRAINT ck_product_attribute_values_value
        CHECK (
            value IS NULL OR (
                value = btrim(value)
                AND char_length(value) BETWEEN 1 AND 1000
            )
        )
);

CREATE INDEX idx_product_attribute_values_attribute_id
    ON product_attribute_values (attribute_id);

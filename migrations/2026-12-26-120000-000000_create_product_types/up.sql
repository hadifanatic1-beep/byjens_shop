-- Product types: reusable schemas that declare which attributes a
-- product of that type may carry. Links between a type and an
-- attribute live in product_type_attributes (many-to-many).

CREATE TABLE product_types (
    id UUID PRIMARY KEY,

    code VARCHAR(100) NOT NULL,
    title_fa VARCHAR(100) NOT NULL,
    title_en VARCHAR(100) NOT NULL,

    description TEXT NULL,

    status VARCHAR(20) NOT NULL,

    created_at TIMESTAMPTZ NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL,

    CONSTRAINT uq_product_types_code
        UNIQUE (code),

    CONSTRAINT ck_product_types_code_format
        CHECK (code ~ '^[a-z0-9]+(-[a-z0-9]+)*$'),

    CONSTRAINT ck_product_types_title_fa
        CHECK (
            char_length(btrim(title_fa)) BETWEEN 1 AND 100
        ),

    CONSTRAINT ck_product_types_title_en
        CHECK (
            char_length(btrim(title_en)) BETWEEN 1 AND 100
        ),

    CONSTRAINT ck_product_types_description
        CHECK (
            description IS NULL OR (
                description = btrim(description)
                AND char_length(description) BETWEEN 1 AND 1000
            )
        ),

    CONSTRAINT ck_product_types_status
        CHECK (
            status IN ('draft', 'active', 'archived')
        ),

    CONSTRAINT ck_product_types_timestamps
        CHECK (created_at <= updated_at)
);

CREATE INDEX idx_product_types_status
    ON product_types(status);

CREATE TABLE product_type_attributes (
    product_type_id UUID NOT NULL,
    attribute_id UUID NOT NULL,

    created_at TIMESTAMPTZ NOT NULL,

    CONSTRAINT product_type_attributes_pkey
        PRIMARY KEY (product_type_id, attribute_id),

    CONSTRAINT fk_product_type_attributes_product_type
        FOREIGN KEY (product_type_id)
        REFERENCES product_types(id)
        ON DELETE CASCADE,

    CONSTRAINT fk_product_type_attributes_attribute
        FOREIGN KEY (attribute_id)
        REFERENCES attributes(id)
        ON DELETE CASCADE
);

CREATE INDEX idx_product_type_attributes_attribute_id
    ON product_type_attributes(attribute_id);

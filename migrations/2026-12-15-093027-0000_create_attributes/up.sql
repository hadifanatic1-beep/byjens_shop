-- Your SQL goes here

CREATE TABLE attributes (
    id UUID PRIMARY KEY,

    code VARCHAR(100) NOT NULL,
    title_fa VARCHAR(100) NOT NULL,
    title_en VARCHAR(100) NOT NULL,

    description TEXT NULL,

    data_type VARCHAR(20) NOT NULL,
    unit VARCHAR(16) NULL,

    status VARCHAR(20) NOT NULL,

    created_at TIMESTAMPTZ NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL,

    CONSTRAINT uq_attributes_code
        UNIQUE (code),

    CONSTRAINT ck_attributes_code_format
        CHECK (code ~ '^[a-z0-9]+(-[a-z0-9]+)*$'),

    CONSTRAINT ck_attributes_title_fa
        CHECK (
            char_length(btrim(title_fa)) BETWEEN 1 AND 100
        ),

    CONSTRAINT ck_attributes_title_en
        CHECK (
            char_length(btrim(title_en)) BETWEEN 1 AND 100
        ),

    CONSTRAINT ck_attributes_description
        CHECK (
            description IS NULL OR (
                description = btrim(description)
                AND char_length(description) BETWEEN 1 AND 1000
            )
        ),

    CONSTRAINT ck_attributes_data_type
        CHECK (
            data_type IN (
                'text',
                'number',
                'boolean',
                'select',
                'multi_select'
            )
        ),

    CONSTRAINT ck_attributes_status
        CHECK (
            status IN ('draft', 'active', 'archived')
        ),

    CONSTRAINT ck_attributes_unit
        CHECK (
            unit IS NULL OR (
                data_type = 'number'
                AND char_length(btrim(unit)) BETWEEN 1 AND 16
            )
        ),

    CONSTRAINT ck_attributes_timestamps
        CHECK (created_at <= updated_at)
);

CREATE TABLE attribute_options (
    id UUID PRIMARY KEY,

    attribute_id UUID NOT NULL,

    code VARCHAR(100) NOT NULL,
    title_fa VARCHAR(100) NOT NULL,
    title_en VARCHAR(100) NOT NULL,

    sort_order INTEGER NOT NULL,
    is_active BOOLEAN NOT NULL,

    CONSTRAINT fk_attribute_options_attribute
        FOREIGN KEY (attribute_id)
        REFERENCES attributes(id)
        ON DELETE RESTRICT,

    CONSTRAINT uq_attribute_options_code
        UNIQUE (attribute_id, code),

    CONSTRAINT uq_attribute_options_sort_order
        UNIQUE (attribute_id, sort_order),

    CONSTRAINT ck_attribute_options_sort_order
        CHECK (sort_order > 0),

    CONSTRAINT ck_attribute_options_code
        CHECK (char_length(btrim(code)) BETWEEN 1 AND 100),

    CONSTRAINT ck_attribute_options_title_fa
        CHECK (
            char_length(btrim(title_fa)) BETWEEN 1 AND 100
        ),

    CONSTRAINT ck_attribute_options_title_en
        CHECK (
            char_length(btrim(title_en)) BETWEEN 1 AND 100
        )
);

CREATE INDEX idx_attributes_status
    ON attributes(status);

CREATE INDEX idx_attributes_data_type
    ON attributes(data_type);

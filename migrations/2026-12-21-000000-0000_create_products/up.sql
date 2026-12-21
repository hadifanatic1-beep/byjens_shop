-- Your SQL goes here

CREATE TABLE products (
    id UUID PRIMARY KEY,

    title_fa VARCHAR(100) NOT NULL,
    title_en VARCHAR(100) NOT NULL,
    slug VARCHAR(120) NOT NULL,
    description TEXT NULL,

    created_at TIMESTAMPTZ NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL,

    CONSTRAINT uq_products_slug
        UNIQUE (slug),

    CONSTRAINT ck_products_slug_format
        CHECK (slug ~ '^[a-z0-9]+(-[a-z0-9]+)*$'),

    CONSTRAINT ck_products_title_fa
        CHECK (char_length(btrim(title_fa)) BETWEEN 1 AND 100),

    CONSTRAINT ck_products_title_en
        CHECK (char_length(btrim(title_en)) BETWEEN 1 AND 100),

    CONSTRAINT ck_products_description
        CHECK (
            description IS NULL OR (
                description = btrim(description)
                AND char_length(description) BETWEEN 1 AND 2000
            )
        ),

    CONSTRAINT ck_products_timestamps
        CHECK (created_at <= updated_at)
);

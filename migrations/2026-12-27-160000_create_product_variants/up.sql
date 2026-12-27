-- Product variants (Phase D): a product's sellable variants, each defined by
-- one selected option per variant-axis attribute of its product type.
-- Combination identity is canonical (sorted attribute:option pairs), so the
-- same combination submitted in any order collides on the unique constraint.
-- SKU is optional and globally unique case-insensitively (expression index);
-- the stored value preserves the submitted casing.
CREATE TABLE product_variants (
    id UUID PRIMARY KEY,

    product_id UUID NOT NULL,

    sku VARCHAR(64) NULL,

    combination_key TEXT NOT NULL,

    price_minor BIGINT NOT NULL,
    stock_quantity BIGINT NOT NULL,

    created_at TIMESTAMPTZ NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL,

    CONSTRAINT fk_product_variants_product
        FOREIGN KEY (product_id)
        REFERENCES products (id)
        ON DELETE CASCADE,

    CONSTRAINT uq_product_variants_combination
        UNIQUE (product_id, combination_key),

    CONSTRAINT ck_product_variants_price_minor
        CHECK (price_minor >= 0),

    CONSTRAINT ck_product_variants_stock_quantity
        CHECK (stock_quantity >= 0),

    CONSTRAINT ck_product_variants_sku
        CHECK (sku IS NULL OR char_length(sku) BETWEEN 1 AND 64)
);

CREATE INDEX idx_product_variants_product_id
    ON product_variants (product_id);

CREATE UNIQUE INDEX uq_product_variants_sku_ci
    ON product_variants (lower(sku))
    WHERE sku IS NOT NULL;

CREATE TABLE variant_attribute_options (
    variant_id UUID NOT NULL,
    attribute_id UUID NOT NULL,
    option_id UUID NOT NULL,

    CONSTRAINT variant_attribute_options_pkey
        PRIMARY KEY (variant_id, attribute_id),

    CONSTRAINT fk_variant_attribute_options_variant
        FOREIGN KEY (variant_id)
        REFERENCES product_variants (id)
        ON DELETE CASCADE,

    -- Same composite-FK pattern as product_attribute_values: the option
    -- must really belong to the attribute.
    CONSTRAINT fk_variant_attribute_options_option
        FOREIGN KEY (attribute_id, option_id)
        REFERENCES attribute_options (attribute_id, id)
        ON DELETE RESTRICT
);

CREATE INDEX idx_variant_attribute_options_attribute_id
    ON variant_attribute_options (attribute_id);

CREATE INDEX idx_variant_attribute_options_option_id
    ON variant_attribute_options (option_id);

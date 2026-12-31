CREATE TABLE delivery_methods (
    id UUID PRIMARY KEY,
    code VARCHAR(32) NOT NULL,
    title VARCHAR(120) NOT NULL,
    fee_minor BIGINT NOT NULL,
    currency VARCHAR(3) NOT NULL,
    min_delivery_days INTEGER NOT NULL,
    max_delivery_days INTEGER NOT NULL,
    is_active BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMPTZ NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL,
    CONSTRAINT ck_delivery_methods_code
        CHECK (code = lower(code) AND code ~ '^[a-z0-9]+(?:-[a-z0-9]+)*$'),
    CONSTRAINT ck_delivery_methods_title
        CHECK (title = btrim(title) AND char_length(title) BETWEEN 1 AND 120),
    CONSTRAINT ck_delivery_methods_fee CHECK (fee_minor >= 0),
    CONSTRAINT ck_delivery_methods_currency
        CHECK (currency = upper(currency) AND currency ~ '^[A-Z]{3}$'),
    CONSTRAINT ck_delivery_methods_eta
        CHECK (min_delivery_days >= 0 AND max_delivery_days >= min_delivery_days),
    CONSTRAINT ck_delivery_methods_timestamps CHECK (created_at <= updated_at)
);

CREATE UNIQUE INDEX uq_delivery_methods_code ON delivery_methods (code);
CREATE INDEX ix_delivery_methods_active ON delivery_methods (is_active, fee_minor, code);

CREATE TABLE delivery_coverage_rules (
    id UUID PRIMARY KEY,
    delivery_method_id UUID NOT NULL,
    country_code VARCHAR(2) NOT NULL,
    region VARCHAR(160),
    city VARCHAR(160),
    postal_code_prefix VARCHAR(32),
    priority INTEGER NOT NULL DEFAULT 0,
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL,
    CONSTRAINT fk_delivery_coverage_rules_method
        FOREIGN KEY (delivery_method_id) REFERENCES delivery_methods(id) ON DELETE CASCADE,
    CONSTRAINT ck_delivery_coverage_rules_country
        CHECK (country_code = upper(country_code) AND country_code ~ '^[A-Z]{2}$'),
    CONSTRAINT ck_delivery_coverage_rules_region
        CHECK (region IS NULL OR (region = btrim(region) AND char_length(region) BETWEEN 1 AND 160)),
    CONSTRAINT ck_delivery_coverage_rules_city
        CHECK (city IS NULL OR (city = btrim(city) AND char_length(city) BETWEEN 1 AND 160)),
    CONSTRAINT ck_delivery_coverage_rules_postal_prefix
        CHECK (postal_code_prefix IS NULL OR
            (postal_code_prefix = btrim(postal_code_prefix) AND char_length(postal_code_prefix) BETWEEN 1 AND 32)),
    CONSTRAINT ck_delivery_coverage_rules_priority CHECK (priority >= 0),
    CONSTRAINT ck_delivery_coverage_rules_timestamps CHECK (created_at <= updated_at)
);

CREATE UNIQUE INDEX uq_delivery_coverage_rules_match
    ON delivery_coverage_rules (
        delivery_method_id,
        country_code,
        COALESCE(region, ''),
        COALESCE(city, ''),
        COALESCE(postal_code_prefix, '')
    );

CREATE INDEX ix_delivery_coverage_rules_lookup
    ON delivery_coverage_rules (country_code, delivery_method_id, is_active, priority DESC);

-- Delivery owns saved recipient addresses. The owner is an opaque Auth identity;
-- deliberately no cross-feature FK is introduced before the Auth bounded context exists.
CREATE TABLE delivery_addresses (
    id UUID PRIMARY KEY,
    owner_user_id UUID NOT NULL,
    label VARCHAR(80),
    recipient_name VARCHAR(160) NOT NULL,
    recipient_phone VARCHAR(32) NOT NULL,
    country_code VARCHAR(2) NOT NULL,
    region VARCHAR(160),
    city VARCHAR(160) NOT NULL,
    postal_code VARCHAR(32),
    address_line_1 VARCHAR(240) NOT NULL,
    address_line_2 VARCHAR(240),
    latitude_e7 INTEGER,
    longitude_e7 INTEGER,
    is_default BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMPTZ NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL,
    CONSTRAINT ck_delivery_addresses_label
        CHECK (label IS NULL OR (label = btrim(label) AND char_length(label) BETWEEN 1 AND 80)),
    CONSTRAINT ck_delivery_addresses_recipient
        CHECK (recipient_name = btrim(recipient_name)
            AND char_length(recipient_name) BETWEEN 1 AND 160
            AND recipient_phone = btrim(recipient_phone)
            AND char_length(recipient_phone) BETWEEN 1 AND 32),
    CONSTRAINT ck_delivery_addresses_country_code
        CHECK (country_code = upper(country_code) AND country_code ~ '^[A-Z]{2}$'),
    CONSTRAINT ck_delivery_addresses_location
        CHECK (city = btrim(city) AND char_length(city) BETWEEN 1 AND 160
            AND (region IS NULL OR (region = btrim(region) AND char_length(region) BETWEEN 1 AND 160))
            AND (postal_code IS NULL OR (postal_code = btrim(postal_code) AND char_length(postal_code) BETWEEN 1 AND 32))),
    CONSTRAINT ck_delivery_addresses_address_lines
        CHECK (address_line_1 = btrim(address_line_1)
            AND char_length(address_line_1) BETWEEN 1 AND 240
            AND (address_line_2 IS NULL OR
                (address_line_2 = btrim(address_line_2) AND char_length(address_line_2) BETWEEN 1 AND 240))),
    CONSTRAINT ck_delivery_addresses_coordinates_pair
        CHECK ((latitude_e7 IS NULL) = (longitude_e7 IS NULL)),
    CONSTRAINT ck_delivery_addresses_latitude
        CHECK (latitude_e7 IS NULL OR latitude_e7 BETWEEN -900000000 AND 900000000),
    CONSTRAINT ck_delivery_addresses_longitude
        CHECK (longitude_e7 IS NULL OR longitude_e7 BETWEEN -1800000000 AND 1800000000),
    CONSTRAINT ck_delivery_addresses_timestamps CHECK (created_at <= updated_at)
);

-- At most one default address per account; users may have no default address.
CREATE UNIQUE INDEX uq_delivery_addresses_default_per_owner
    ON delivery_addresses (owner_user_id)
    WHERE is_default;

CREATE INDEX ix_delivery_addresses_owner_created
    ON delivery_addresses (owner_user_id, created_at DESC, id DESC);

-- Orders own immutable checkout snapshots. buyer_user_id is an opaque
-- identity from Authentication/User; deliberately no cross-feature FK.
CREATE TABLE orders (
    id UUID PRIMARY KEY,
    number VARCHAR(32) NOT NULL,
    buyer_user_id UUID NOT NULL,
    status VARCHAR(24) NOT NULL,
    buyer_first_name VARCHAR(80) NOT NULL,
    buyer_last_name VARCHAR(80) NOT NULL,
    buyer_phone VARCHAR(32) NOT NULL,
    buyer_email VARCHAR(254),
    recipient_name VARCHAR(160) NOT NULL,
    recipient_phone VARCHAR(32) NOT NULL,
    shipping_country VARCHAR(160) NOT NULL,
    shipping_region VARCHAR(160),
    shipping_city VARCHAR(160) NOT NULL,
    shipping_postal_code VARCHAR(32),
    shipping_address_line_1 VARCHAR(240) NOT NULL,
    shipping_address_line_2 VARCHAR(240),
    shipping_latitude_e7 INTEGER,
    shipping_longitude_e7 INTEGER,
    currency VARCHAR(3) NOT NULL,
    subtotal_minor BIGINT NOT NULL,
    total_minor BIGINT NOT NULL,
    total_quantity BIGINT NOT NULL,
    reservation_expires_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL,
    CONSTRAINT uq_orders_number UNIQUE (number),
    CONSTRAINT ck_orders_number_format
        CHECK (number = btrim(number) AND number ~ '^[A-Z0-9]+(-[A-Z0-9]+)*$'),
    CONSTRAINT ck_orders_status
        CHECK (status IN (
            'pending_payment', 'confirmed', 'processing',
            'partially_fulfilled', 'fulfilled', 'cancelled', 'expired'
        )),
    CONSTRAINT ck_orders_buyer_name
        CHECK (buyer_first_name = btrim(buyer_first_name)
            AND char_length(buyer_first_name) BETWEEN 1 AND 80
            AND buyer_last_name = btrim(buyer_last_name)
            AND char_length(buyer_last_name) BETWEEN 1 AND 80),
    CONSTRAINT ck_orders_buyer_phone
        CHECK (buyer_phone = btrim(buyer_phone) AND char_length(buyer_phone) BETWEEN 1 AND 32),
    CONSTRAINT ck_orders_recipient
        CHECK (recipient_name = btrim(recipient_name)
            AND char_length(recipient_name) BETWEEN 1 AND 160
            AND recipient_phone = btrim(recipient_phone)
            AND char_length(recipient_phone) BETWEEN 1 AND 32),
    CONSTRAINT ck_orders_shipping_address
        CHECK (shipping_country = btrim(shipping_country)
            AND char_length(shipping_country) BETWEEN 1 AND 160
            AND shipping_city = btrim(shipping_city)
            AND char_length(shipping_city) BETWEEN 1 AND 160
            AND shipping_address_line_1 = btrim(shipping_address_line_1)
            AND char_length(shipping_address_line_1) BETWEEN 1 AND 240),
    CONSTRAINT ck_orders_coordinates_pair
        CHECK ((shipping_latitude_e7 IS NULL) = (shipping_longitude_e7 IS NULL)),
    CONSTRAINT ck_orders_latitude
        CHECK (shipping_latitude_e7 IS NULL OR shipping_latitude_e7 BETWEEN -900000000 AND 900000000),
    CONSTRAINT ck_orders_longitude
        CHECK (shipping_longitude_e7 IS NULL OR shipping_longitude_e7 BETWEEN -1800000000 AND 1800000000),
    CONSTRAINT ck_orders_currency
        CHECK (currency = upper(currency) AND currency ~ '^[A-Z]{3}$'),
    CONSTRAINT ck_orders_amounts
        CHECK (subtotal_minor >= 0 AND total_minor >= 0 AND subtotal_minor = total_minor),
    CONSTRAINT ck_orders_quantity CHECK (total_quantity > 0),
    CONSTRAINT ck_orders_timestamps CHECK (created_at <= updated_at),
    CONSTRAINT ck_orders_reservation_expiry
        CHECK (reservation_expires_at IS NULL OR reservation_expires_at > created_at)
);

CREATE INDEX ix_orders_buyer_created
    ON orders (buyer_user_id, created_at DESC, id DESC);
CREATE INDEX ix_orders_status_created
    ON orders (status, created_at, id);

CREATE TABLE order_items (
    id UUID PRIMARY KEY,
    order_id UUID NOT NULL,
    product_id UUID NOT NULL,
    variant_id UUID,
    sku_snapshot VARCHAR(100),
    title_snapshot VARCHAR(240) NOT NULL,
    quantity BIGINT NOT NULL,
    fulfilled_quantity BIGINT NOT NULL DEFAULT 0,
    unit_price_minor BIGINT NOT NULL,
    line_total_minor BIGINT NOT NULL,
    CONSTRAINT fk_order_items_order
        FOREIGN KEY (order_id) REFERENCES orders (id) ON DELETE CASCADE,
    CONSTRAINT ck_order_items_title
        CHECK (title_snapshot = btrim(title_snapshot)
            AND char_length(title_snapshot) BETWEEN 1 AND 240),
    CONSTRAINT ck_order_items_quantity
        CHECK (quantity > 0 AND fulfilled_quantity BETWEEN 0 AND quantity),
    CONSTRAINT ck_order_items_money
        CHECK (unit_price_minor >= 0 AND line_total_minor >= 0
            AND line_total_minor = unit_price_minor * quantity)
);

CREATE UNIQUE INDEX uq_order_items_product_without_variant
    ON order_items (order_id, product_id)
    WHERE variant_id IS NULL;
CREATE UNIQUE INDEX uq_order_items_product_variant
    ON order_items (order_id, product_id, variant_id)
    WHERE variant_id IS NOT NULL;
CREATE INDEX ix_order_items_order_id ON order_items (order_id, id);

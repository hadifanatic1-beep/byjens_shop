-- Commerce fields for products: optional category, price in minor units,
-- and stock quantity. Existing rows start uncategorized, free (0), in IRR,
-- with no stock.
ALTER TABLE products
    ADD COLUMN category_id UUID NULL,
    ADD COLUMN price_minor BIGINT NOT NULL DEFAULT 0,
    ADD COLUMN currency VARCHAR(3) NOT NULL DEFAULT 'IRR',
    ADD COLUMN stock_quantity BIGINT NOT NULL DEFAULT 0,
    ADD CONSTRAINT fk_products_category
        FOREIGN KEY (category_id)
        REFERENCES categories (id)
        ON DELETE SET NULL,
    ADD CONSTRAINT ck_products_price_minor
        CHECK (price_minor >= 0),
    ADD CONSTRAINT ck_products_currency
        CHECK (currency ~ '^[A-Z]{3}$'),
    ADD CONSTRAINT ck_products_stock_quantity
        CHECK (stock_quantity >= 0);

CREATE INDEX idx_products_category_id
    ON products (category_id);

CREATE TABLE product_images (
    id UUID PRIMARY KEY,

    product_id UUID NOT NULL,

    url TEXT NOT NULL,
    alt_text TEXT NULL,

    sort_order INTEGER NOT NULL,

    CONSTRAINT fk_product_images_product
        FOREIGN KEY (product_id)
        REFERENCES products (id)
        ON DELETE CASCADE,

    CONSTRAINT uq_product_images_url
        UNIQUE (product_id, url),

    CONSTRAINT uq_product_images_sort_order
        UNIQUE (product_id, sort_order),

    CONSTRAINT ck_product_images_sort_order
        CHECK (sort_order > 0),

    CONSTRAINT ck_product_images_url
        CHECK (
            url = btrim(url)
            AND char_length(url) BETWEEN 1 AND 2000
            AND (
                url LIKE 'https://%'
                OR url LIKE 'http://%'
                OR (url LIKE '/%' AND url NOT LIKE '//%')
            )
        ),

    CONSTRAINT ck_product_images_alt_text
        CHECK (
            alt_text IS NULL OR (
                alt_text = btrim(alt_text)
                AND char_length(alt_text) BETWEEN 1 AND 500
            )
        )
);

CREATE INDEX idx_product_images_product_id
    ON product_images (product_id);

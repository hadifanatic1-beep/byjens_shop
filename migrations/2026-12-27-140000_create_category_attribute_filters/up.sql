-- Explicit per-category storefront filter configuration.
-- A category owns which attributes shoppers can filter by (and in
-- which order); the configuration is independent of the category's
-- informational product_type_id association.
CREATE TABLE category_attribute_filters (
    category_id UUID NOT NULL,
    attribute_id UUID NOT NULL,
    sort_order INTEGER NOT NULL,

    CONSTRAINT category_attribute_filters_pkey
        PRIMARY KEY (category_id, attribute_id),

    CONSTRAINT fk_category_attribute_filters_category
        FOREIGN KEY (category_id)
        REFERENCES categories (id)
        ON DELETE CASCADE,

    CONSTRAINT fk_category_attribute_filters_attribute
        FOREIGN KEY (attribute_id)
        REFERENCES attributes (id)
        ON DELETE RESTRICT,

    CONSTRAINT uq_category_attribute_filters_sort_order
        UNIQUE (category_id, sort_order),

    CONSTRAINT ck_category_attribute_filters_sort_order
        CHECK (sort_order > 0)
);

CREATE INDEX idx_category_attribute_filters_attribute_id
    ON category_attribute_filters (attribute_id);

-- One-time backfill preserving the previously derived behavior as
-- explicit data: categories with a product type inherit its current
-- links as their initial filter configuration. From this deploy on,
-- the two evolve independently.
INSERT INTO category_attribute_filters (category_id, attribute_id, sort_order)
SELECT
    c.id,
    pta.attribute_id,
    ROW_NUMBER() OVER (
        PARTITION BY c.id
        ORDER BY pta.created_at, pta.attribute_id
    )::int
FROM categories c
JOIN product_type_attributes pta
    ON pta.product_type_id = c.product_type_id
WHERE c.product_type_id IS NOT NULL;

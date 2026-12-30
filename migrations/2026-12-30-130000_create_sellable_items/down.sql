DROP TRIGGER IF EXISTS trg_products_sellable_item_cardinality
    ON products;
DROP TRIGGER IF EXISTS trg_product_variants_sellable_item_cardinality
    ON product_variants;
DROP TRIGGER IF EXISTS trg_sellable_items_cardinality
    ON sellable_items;
DROP FUNCTION IF EXISTS check_sellable_item_cardinality();
DROP FUNCTION IF EXISTS check_product_variants_sellable_item_cardinality();
DROP FUNCTION IF EXISTS check_products_sellable_item_cardinality();
DROP FUNCTION IF EXISTS validate_product_sellable_item_cardinality(UUID);

DROP TABLE IF EXISTS sellable_items;

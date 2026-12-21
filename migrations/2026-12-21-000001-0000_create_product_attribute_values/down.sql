-- This file should undo anything in `up.sql`
DROP TABLE product_attribute_values;

ALTER TABLE attribute_options
DROP CONSTRAINT uq_attribute_options_attribute_id;

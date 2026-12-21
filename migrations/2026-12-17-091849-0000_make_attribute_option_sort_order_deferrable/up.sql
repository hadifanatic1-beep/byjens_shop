-- Your SQL goes here
ALTER TABLE attribute_options
DROP CONSTRAINT uq_attribute_options_sort_order;

ALTER TABLE attribute_options ADD CONSTRAINT uq_attribute_options_sort_order UNIQUE (attribute_id, sort_order) DEFERRABLE INITIALLY IMMEDIATE;
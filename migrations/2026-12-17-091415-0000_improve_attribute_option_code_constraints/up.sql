-- Your SQL goes here
ALTER TABLE attribute_options
ADD CONSTRAINT ck_attribute_options_code_format
CHECK (
    code ~ '^[a-z0-9]+(-[a-z0-9]+)*$'
);
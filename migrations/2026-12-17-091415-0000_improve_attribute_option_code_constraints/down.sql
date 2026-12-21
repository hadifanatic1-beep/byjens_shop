-- This file should undo anything in `up.sql`
ALTER TABLE attribute_options
DROP CONSTRAINT ck_attribute_options_code_format;
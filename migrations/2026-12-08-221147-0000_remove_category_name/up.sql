-- Your SQL goes here
-- Delete all existing categories.
DELETE FROM categories;

-- Remove the old name column.
ALTER TABLE categories
DROP COLUMN name;

-- Make titles required.
ALTER TABLE categories
ALTER COLUMN title_fa
SET
    NOT NULL,
ALTER COLUMN title_en
SET
    NOT NULL;
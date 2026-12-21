-- This file should undo anything in `up.sql`
ALTER TABLE categories
ADD COLUMN name VARCHAR(100);

ALTER TABLE categories
ALTER COLUMN title_fa
DROP NOT NULL,
ALTER COLUMN title_en
DROP NOT NULL;
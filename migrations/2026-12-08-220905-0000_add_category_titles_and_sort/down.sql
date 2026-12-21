-- This file should undo anything in `up.sql`
ALTER TABLE categories
DROP COLUMN title_fa,
DROP COLUMN title_en,
DROP COLUMN sort;
-- This file should undo anything in `up.sql`
ALTER TABLE categories RENAME CONSTRAINT categories_slug_unique TO categories_slug_key;
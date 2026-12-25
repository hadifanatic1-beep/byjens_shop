ALTER TABLE categories
    DROP CONSTRAINT ck_categories_timestamps,
    DROP CONSTRAINT ck_categories_description,
    DROP CONSTRAINT ck_categories_slug_format,
    DROP CONSTRAINT ck_categories_title_en,
    DROP CONSTRAINT ck_categories_title_fa;

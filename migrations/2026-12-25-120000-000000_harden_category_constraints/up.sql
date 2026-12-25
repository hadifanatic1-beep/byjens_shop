-- Align database constraints for categories with the domain rules that
-- already exist in Rust (title lengths, slug format, trimmed description),
-- so invalid rows cannot be written even bypassing the application.

-- Normalize legacy rows before adding the checks (same approach as the
-- multi_select migration): trim titles, and drop blank/oversized-looking
-- descriptions back to a trimmed value or NULL.
UPDATE categories
SET title_fa = btrim(title_fa),
    title_en = btrim(title_en),
    slug = lower(btrim(slug)),
    description = CASE
        WHEN description IS NULL OR btrim(description) = '' THEN NULL
        ELSE btrim(description)
    END;

ALTER TABLE categories
    ADD CONSTRAINT ck_categories_title_fa
        CHECK (char_length(btrim(title_fa)) BETWEEN 1 AND 100),
    ADD CONSTRAINT ck_categories_title_en
        CHECK (char_length(btrim(title_en)) BETWEEN 1 AND 100),
    ADD CONSTRAINT ck_categories_slug_format
        CHECK (slug ~ '^[a-z0-9]+(-[a-z0-9]+)*$'),
    ADD CONSTRAINT ck_categories_description
        CHECK (
            description IS NULL OR (
                description = btrim(description)
                AND char_length(description) BETWEEN 1 AND 2000
            )
        ),
    ADD CONSTRAINT ck_categories_timestamps
        CHECK (created_at <= updated_at);

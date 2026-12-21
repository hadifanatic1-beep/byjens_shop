CREATE TABLE
    categories (
        id UUID PRIMARY KEY,
        name VARCHAR(100) NOT NULL,
        slug VARCHAR(120) NOT NULL UNIQUE,
        description TEXT,
        parent_id UUID REFERENCES categories (id) ON DELETE RESTRICT,
        created_at TIMESTAMPTZ NOT NULL DEFAULT NOW (),
        updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW (),
        CONSTRAINT categories_no_self_parent CHECK (id <> parent_id)
    );

CREATE INDEX idx_categories_parent_id ON categories (parent_id);
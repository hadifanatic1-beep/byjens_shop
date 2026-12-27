-- Per-link semantics for product_type_attributes: whether products of
-- the type must carry the attribute (is_required) and whether the
-- attribute distinguishes variants (is_variant_axis). Existing links
-- default to optional / non-axis, preserving current behavior.
ALTER TABLE product_type_attributes
    ADD COLUMN is_required BOOLEAN NOT NULL DEFAULT false,
    ADD COLUMN is_variant_axis BOOLEAN NOT NULL DEFAULT false;

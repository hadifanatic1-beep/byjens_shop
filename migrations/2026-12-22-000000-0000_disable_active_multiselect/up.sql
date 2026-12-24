-- Multi-select is modelled in Attribute but is not yet supported by Product
-- persistence. Keep draft definitions possible, but do not permit activating
-- them until Product stores and validates multiple option IDs.
-- Existing Product values are preserved; only the unsupported definition is
-- moved back to draft so this constraint can be introduced safely.
UPDATE attributes
SET status = 'draft',
    updated_at = GREATEST(updated_at, NOW())
WHERE data_type = 'multi_select'
  AND status = 'active';

ALTER TABLE attributes
    ADD CONSTRAINT ck_attributes_multiselect_not_active
    CHECK (data_type <> 'multi_select' OR status <> 'active');

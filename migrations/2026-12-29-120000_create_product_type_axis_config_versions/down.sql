DROP TRIGGER IF EXISTS trg_product_types_current_pointer_sealed
    ON product_types;
DROP TRIGGER IF EXISTS trg_product_type_axis_config_versions_pointer_target
    ON product_type_axis_config_versions;
DROP TRIGGER IF EXISTS trg_product_type_axis_config_version_axes_immutable_if_sealed
    ON product_type_axis_config_version_axes;
DROP TRIGGER IF EXISTS trg_product_type_axis_config_versions_immutable
    ON product_type_axis_config_versions;
DROP FUNCTION IF EXISTS check_axis_config_current_pointer_sealed();
DROP FUNCTION IF EXISTS check_axis_config_version_pointer_target();
DROP FUNCTION IF EXISTS reject_sealed_axis_config_axis_change();
DROP FUNCTION IF EXISTS reject_axis_config_version_mutation();

DROP INDEX IF EXISTS idx_product_types_current_axis_config_version_id;

ALTER TABLE product_types
    DROP CONSTRAINT IF EXISTS fk_product_types_current_axis_config_version;
ALTER TABLE product_types
    DROP COLUMN IF EXISTS current_axis_config_version_id;

DROP TABLE IF EXISTS product_type_axis_config_version_axes;
DROP TABLE IF EXISTS product_type_axis_config_versions;

use crate::features::attribute::domain::AttributeDataType;

use super::attribute_mapping_error::AttributeMappingError;

pub fn attribute_data_type_to_db(data_type: AttributeDataType) -> &'static str {
    data_type.as_str()
}

pub fn attribute_data_type_from_db(
    value: &str,
) -> Result<AttributeDataType, AttributeMappingError> {
    AttributeDataType::parse(value)
        .ok_or_else(|| AttributeMappingError::InvalidDataType(value.to_owned()))
}

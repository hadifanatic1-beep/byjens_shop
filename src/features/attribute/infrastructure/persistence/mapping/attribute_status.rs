use crate::features::attribute::{
    domain::AttributeStatus,
    infrastructure::persistence::mapping::attribute_mapping_error::AttributeMappingError,
};

pub fn attribute_status_to_db(status: AttributeStatus) -> &'static str {
    status.as_str()
}

pub fn attribute_status_from_db(value: &str) -> Result<AttributeStatus, AttributeMappingError> {
    AttributeStatus::parse(value)
        .ok_or_else(|| AttributeMappingError::InvalidStatus(value.to_owned()))
}

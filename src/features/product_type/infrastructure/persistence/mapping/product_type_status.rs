use crate::features::product_type::{
    domain::ProductTypeStatus,
    infrastructure::persistence::mapping::product_type_mapping_error::ProductTypeMappingError,
};

pub fn product_type_status_to_db(status: ProductTypeStatus) -> &'static str {
    status.as_str()
}

pub fn product_type_status_from_db(
    value: &str,
) -> Result<ProductTypeStatus, ProductTypeMappingError> {
    ProductTypeStatus::parse(value)
        .ok_or_else(|| ProductTypeMappingError::InvalidStatus(value.to_owned()))
}

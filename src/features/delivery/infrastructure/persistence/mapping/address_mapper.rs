use crate::features::delivery::{
    application::ports::DeliveryAddressRepositoryError,
    domain::{DeliveryAddress, DeliveryAddressError},
    infrastructure::persistence::models::DeliveryAddressRow,
};

pub fn map_address_row(
    row: DeliveryAddressRow,
) -> Result<DeliveryAddress, DeliveryAddressRepositoryError> {
    DeliveryAddress::reconstitute(
        row.id,
        row.owner_user_id,
        row.label,
        row.recipient_name,
        row.recipient_phone,
        row.country_code,
        row.region,
        row.city,
        row.postal_code,
        row.address_line_1,
        row.address_line_2,
        row.latitude_e7,
        row.longitude_e7,
        row.is_default,
        row.created_at,
        row.updated_at,
    )
    .map_err(|error: DeliveryAddressError| {
        DeliveryAddressRepositoryError::InvalidStoredData(error.to_string())
    })
}

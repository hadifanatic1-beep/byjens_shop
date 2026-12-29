use crate::{
    features::product_type::{
        application::ports::AxisConfigRepositoryError,
        domain::{
            AxisConfig, AxisConfigStatus, AxisConfigVersionId, AxisConfigVersionNo,
        },
        infrastructure::persistence::models::AxisConfigVersionRow,
    },
    shared::kernel::{AttributeId, ProductTypeId},
};

pub fn axis_config_status_to_db(status: AxisConfigStatus) -> &'static str {
    status.as_str()
}

pub fn axis_config_status_from_db(
    value: &str,
) -> Result<AxisConfigStatus, AxisConfigRepositoryError> {
    AxisConfigStatus::parse(value).ok_or_else(|| {
        AxisConfigRepositoryError::InvalidStoredData(format!(
            "unknown axis config version status '{value}'"
        ))
    })
}

/// Maps a stored version row plus its ordered axis attribute ids
/// to the domain aggregate, validating the stored invariants
/// (status/sealed_at consistency, unique axes) through the
/// aggregate's reconstitution.
pub fn map_axis_config_row(
    row: AxisConfigVersionRow,
    attribute_ids: Vec<AttributeId>,
) -> Result<AxisConfig, AxisConfigRepositoryError> {
    let version_no = AxisConfigVersionNo::new(row.version_no).map_err(|error| {
        AxisConfigRepositoryError::InvalidStoredData(error.to_string())
    })?;

    let status = axis_config_status_from_db(&row.status)?;

    AxisConfig::reconstitute(
        AxisConfigVersionId::from_uuid(row.id),
        ProductTypeId::from_uuid(row.product_type_id),
        version_no,
        status,
        attribute_ids,
        row.created_at,
        row.sealed_at,
    )
    .map_err(|error| {
        AxisConfigRepositoryError::InvalidStoredData(error.to_string())
    })
}

use crate::features::delivery::{
    application::ports::DeliveryCatalogRepositoryError,
    domain::{
        DeliveryCoverageRule, DeliveryCoverageRuleError, DeliveryMethod, DeliveryMethodError,
    },
    infrastructure::persistence::models::{DeliveryCoverageRuleRow, DeliveryMethodRow},
};

pub fn map_method_row(
    row: DeliveryMethodRow,
) -> Result<DeliveryMethod, DeliveryCatalogRepositoryError> {
    DeliveryMethod::reconstitute(
        row.id,
        row.code,
        row.title,
        row.fee_minor,
        row.currency,
        row.min_delivery_days,
        row.max_delivery_days,
        row.is_active,
        row.created_at,
        row.updated_at,
    )
    .map_err(|error: DeliveryMethodError| {
        DeliveryCatalogRepositoryError::InvalidStoredData(error.to_string())
    })
}

pub fn map_coverage_rule_row(
    row: DeliveryCoverageRuleRow,
) -> Result<DeliveryCoverageRule, DeliveryCatalogRepositoryError> {
    DeliveryCoverageRule::reconstitute(
        row.id,
        row.delivery_method_id,
        row.country_code,
        row.region,
        row.city,
        row.postal_code_prefix,
        row.priority,
        row.is_active,
        row.created_at,
        row.updated_at,
    )
    .map_err(|error: DeliveryCoverageRuleError| {
        DeliveryCatalogRepositoryError::InvalidStoredData(error.to_string())
    })
}

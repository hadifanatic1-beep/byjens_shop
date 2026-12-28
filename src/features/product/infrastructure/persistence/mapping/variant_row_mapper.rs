use std::collections::HashMap;

use crate::{
    features::product::{
        application::ports::ProductVariantRepositoryError,
        domain::{ProductId, ProductVariant, ProductVariantId, VariantAttributeOption},
        infrastructure::persistence::models::{ProductVariantRow, VariantAttributeOptionRow},
    },
    shared::kernel::{AttributeId, AttributeOptionId},
};

fn map_variant_row(
    row: ProductVariantRow,
    option_rows: Vec<VariantAttributeOptionRow>,
) -> Result<ProductVariant, ProductVariantRepositoryError> {
    let combination: Vec<VariantAttributeOption> = option_rows
        .into_iter()
        .map(|option| VariantAttributeOption {
            attribute_id: AttributeId::from_uuid(option.attribute_id),
            option_id: AttributeOptionId::from_uuid(option.option_id),
        })
        .collect();

    let variant = ProductVariant::reconstitute(
        ProductVariantId::from_uuid(row.id),
        ProductId::from_uuid(row.product_id),
        row.sku,
        row.price_minor,
        row.stock_quantity,
        combination,
        row.created_at,
        row.updated_at,
    )
    .map_err(|error| ProductVariantRepositoryError::InvalidStoredData(error.to_string()))?;

    if variant.combination_key() != row.combination_key {
        return Err(ProductVariantRepositoryError::InvalidStoredData(
            "Stored variant combination key does not match its combination".to_owned(),
        ));
    }

    Ok(variant)
}

/// Groups already-ordered option rows under their variants. Callers
/// order option rows by (variant_id, attribute_id) so each variant's
/// combination arrives in canonical order.
pub fn map_product_variant_rows(
    variant_rows: Vec<ProductVariantRow>,
    option_rows: Vec<VariantAttributeOptionRow>,
) -> Result<Vec<ProductVariant>, ProductVariantRepositoryError> {
    let mut options_by_variant_id: HashMap<uuid::Uuid, Vec<VariantAttributeOptionRow>> =
        HashMap::new();

    for row in option_rows {
        options_by_variant_id
            .entry(row.variant_id)
            .or_default()
            .push(row);
    }

    variant_rows
        .into_iter()
        .map(|row| {
            let options = options_by_variant_id.remove(&row.id).unwrap_or_default();
            map_variant_row(row, options)
        })
        .collect()
}

use std::collections::{HashMap, HashSet};

use crate::features::{
    attribute::domain::{AttributeId, AttributeOptionId},
    product::{
        application::ports::ProductRepositoryError,
        constraints::PRODUCT_DESCRIPTION_MAX_LENGTH,
        domain::{
            Product, ProductAttributeValue, ProductId, ProductSlug, ProductTitleEn, ProductTitleFa,
        },
        infrastructure::persistence::models::{ProductAttributeValueRow, ProductRow},
    },
};

impl TryFrom<ProductAttributeValueRow> for ProductAttributeValue {
    type Error = ProductRepositoryError;

    fn try_from(row: ProductAttributeValueRow) -> Result<Self, Self::Error> {
        let option_id = row.option_id.map(AttributeOptionId::from_uuid);

        ProductAttributeValue::reconstitute(
            AttributeId::from_uuid(row.attribute_id),
            option_id,
            row.value,
        )
        .map_err(|error| ProductRepositoryError::InvalidStoredData(error.to_string()))
    }
}

pub fn map_product_attribute_value_rows(
    rows: Vec<ProductAttributeValueRow>,
) -> Result<Vec<ProductAttributeValue>, ProductRepositoryError> {
    rows.into_iter()
        .map(ProductAttributeValue::try_from)
        .collect()
}

pub fn map_product_row(
    row: ProductRow,
    attribute_values: Vec<ProductAttributeValue>,
) -> Result<Product, ProductRepositoryError> {
    let title_fa = ProductTitleFa::new(row.title_fa)
        .map_err(|error| ProductRepositoryError::InvalidStoredData(error.to_string()))?;

    let title_en = ProductTitleEn::new(row.title_en)
        .map_err(|error| ProductRepositoryError::InvalidStoredData(error.to_string()))?;

    let slug = ProductSlug::new(row.slug)
        .map_err(|error| ProductRepositoryError::InvalidStoredData(error.to_string()))?;

    validate_stored_description(row.description.as_deref())?;

    if row.created_at > row.updated_at {
        return Err(ProductRepositoryError::InvalidStoredData(
            "Stored product creation time cannot be later than its update time".to_owned(),
        ));
    }

    ensure_no_duplicate_attribute_values(&attribute_values)?;

    Ok(Product::reconstitute(
        ProductId::from_uuid(row.id),
        title_fa,
        title_en,
        slug,
        row.description,
        attribute_values,
        row.created_at,
        row.updated_at,
    ))
}

pub fn map_product_rows(
    rows: Vec<ProductRow>,
    attribute_value_rows: Vec<ProductAttributeValueRow>,
) -> Result<Vec<Product>, ProductRepositoryError> {
    let mut values_by_product_id: HashMap<uuid::Uuid, Vec<ProductAttributeValue>> = HashMap::new();

    for row in attribute_value_rows {
        let product_id = row.product_id;
        let value = ProductAttributeValue::try_from(row)?;

        values_by_product_id
            .entry(product_id)
            .or_default()
            .push(value);
    }

    rows.into_iter()
        .map(|row| {
            let attribute_values = values_by_product_id.remove(&row.id).unwrap_or_default();

            map_product_row(row, attribute_values)
        })
        .collect()
}

fn validate_stored_description(description: Option<&str>) -> Result<(), ProductRepositoryError> {
    if description.is_some_and(|value| {
        value.is_empty()
            || value.trim() != value
            || value.chars().count() > PRODUCT_DESCRIPTION_MAX_LENGTH
    }) {
        return Err(ProductRepositoryError::InvalidStoredData(
            "Stored product description is invalid".to_owned(),
        ));
    }

    Ok(())
}

fn ensure_no_duplicate_attribute_values(
    attribute_values: &[ProductAttributeValue],
) -> Result<(), ProductRepositoryError> {
    let mut attribute_ids = HashSet::new();

    for value in attribute_values {
        if !attribute_ids.insert(value.attribute_id()) {
            return Err(ProductRepositoryError::InvalidStoredData(
                "Stored product has duplicate attribute values".to_owned(),
            ));
        }
    }

    Ok(())
}

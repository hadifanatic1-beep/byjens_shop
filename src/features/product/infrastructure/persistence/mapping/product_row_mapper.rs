use std::collections::{HashMap, HashSet};

use crate::{
    features::product::{
        application::ports::ProductRepositoryError,
        constraints::{PRODUCT_CURRENCY_LENGTH, PRODUCT_DESCRIPTION_MAX_LENGTH},
        domain::{
            Product, ProductAttributeValue, ProductId, ProductImage, ProductSlug, ProductTitleEn,
            ProductTitleFa,
        },
        infrastructure::persistence::models::{
            ProductAttributeValueRow, ProductCategoryRow, ProductImageRow, ProductRow,
        },
    },
    shared::kernel::{
        AttributeId, AttributeOptionId, CategoryId, ProductTypeAxisConfigVersionId, ProductTypeId,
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

impl TryFrom<ProductImageRow> for ProductImage {
    type Error = ProductRepositoryError;

    fn try_from(row: ProductImageRow) -> Result<Self, Self::Error> {
        ProductImage::new(row.url, row.alt_text)
            .map_err(|error| ProductRepositoryError::InvalidStoredData(error.to_string()))
    }
}

pub fn map_product_image_rows(
    rows: Vec<ProductImageRow>,
) -> Result<Vec<ProductImage>, ProductRepositoryError> {
    rows.into_iter().map(ProductImage::try_from).collect()
}

pub fn map_product_row(
    row: ProductRow,
    categories: Vec<CategoryId>,
    attribute_values: Vec<ProductAttributeValue>,
    images: Vec<ProductImage>,
) -> Result<Product, ProductRepositoryError> {
    validate_stored_commerce_fields(&row)?;
    validate_stored_description(row.description.as_deref())?;

    let title_fa = ProductTitleFa::new(row.title_fa)
        .map_err(|error| ProductRepositoryError::InvalidStoredData(error.to_string()))?;

    let title_en = ProductTitleEn::new(row.title_en)
        .map_err(|error| ProductRepositoryError::InvalidStoredData(error.to_string()))?;

    let slug = ProductSlug::new(row.slug)
        .map_err(|error| ProductRepositoryError::InvalidStoredData(error.to_string()))?;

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
        categories,
        ProductTypeId::from_uuid(row.product_type_id),
        ProductTypeAxisConfigVersionId::from_uuid(row.axis_config_version_id),
        row.price_minor,
        row.currency,
        row.stock_quantity,
        images,
        attribute_values,
        row.created_at,
        row.updated_at,
    ))
}

pub fn map_product_rows(
    rows: Vec<ProductRow>,
    category_rows: Vec<ProductCategoryRow>,
    attribute_value_rows: Vec<ProductAttributeValueRow>,
    image_rows: Vec<ProductImageRow>,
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

    // Rows arrive ordered by (product, created_at, category), so
    // pushing preserves each product's membership order.
    let mut categories_by_product_id: HashMap<uuid::Uuid, Vec<CategoryId>> = HashMap::new();

    for row in category_rows {
        categories_by_product_id
            .entry(row.product_id)
            .or_default()
            .push(CategoryId::from_uuid(row.category_id));
    }

    let mut images_by_product_id: HashMap<uuid::Uuid, Vec<ProductImage>> = HashMap::new();

    for row in image_rows {
        let product_id = row.product_id;
        let image = ProductImage::try_from(row)?;

        images_by_product_id
            .entry(product_id)
            .or_default()
            .push(image);
    }

    rows.into_iter()
        .map(|row| {
            let attribute_values = values_by_product_id.remove(&row.id).unwrap_or_default();
            let categories = categories_by_product_id.remove(&row.id).unwrap_or_default();
            let images = images_by_product_id.remove(&row.id).unwrap_or_default();

            map_product_row(row, categories, attribute_values, images)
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

fn validate_stored_commerce_fields(row: &ProductRow) -> Result<(), ProductRepositoryError> {
    let invalid = row.price_minor < 0
        || row.stock_quantity < 0
        || row.currency.len() != PRODUCT_CURRENCY_LENGTH
        || !row.currency.bytes().all(|byte| byte.is_ascii_alphabetic());

    if invalid {
        return Err(ProductRepositoryError::InvalidStoredData(
            "Stored product price, currency, or stock is invalid".to_owned(),
        ));
    }

    Ok(())
}

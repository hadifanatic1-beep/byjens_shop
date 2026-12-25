use std::collections::HashSet;

use crate::{
    features::product::{
        constraints::{
            PRODUCT_ATTRIBUTE_VALUE_MAX_LENGTH, PRODUCT_CURRENCY_LENGTH,
            PRODUCT_DESCRIPTION_MAX_LENGTH, PRODUCT_IMAGE_ALT_MAX_LENGTH,
            PRODUCT_IMAGE_URL_MAX_LENGTH, PRODUCT_SLUG_MAX_LENGTH, PRODUCT_SLUG_MIN_LENGTH,
            PRODUCT_TITLE_EN_MAX_LENGTH, PRODUCT_TITLE_EN_MIN_LENGTH, PRODUCT_TITLE_FA_MAX_LENGTH,
            PRODUCT_TITLE_FA_MIN_LENGTH,
        },
        presentation::requests::{ProductAttributeValueRequest, ProductImageRequest},
    },
    shared::{
        http::fields::{FieldValue, NullableField},
        validation::SLUG_REGEX,
    },
};

pub fn validate_product_title_fa<T>(field: &T, _: &()) -> garde::Result
where
    T: FieldValue<String>,
{
    let Some(value) = field.as_optional_ref() else {
        return Ok(());
    };

    let length = value.trim().chars().count();

    if !(PRODUCT_TITLE_FA_MIN_LENGTH..=PRODUCT_TITLE_FA_MAX_LENGTH).contains(&length) {
        return Err(garde::Error::new("product title has an invalid length"));
    }

    Ok(())
}

pub fn validate_product_title_en<T>(field: &T, _: &()) -> garde::Result
where
    T: FieldValue<String>,
{
    let Some(value) = field.as_optional_ref() else {
        return Ok(());
    };

    let length = value.trim().chars().count();

    if !(PRODUCT_TITLE_EN_MIN_LENGTH..=PRODUCT_TITLE_EN_MAX_LENGTH).contains(&length) {
        return Err(garde::Error::new("product title has an invalid length"));
    }

    Ok(())
}

pub fn validate_product_slug<T>(field: &T, _: &()) -> garde::Result
where
    T: FieldValue<String>,
{
    let Some(value) = field.as_optional_ref() else {
        return Ok(());
    };

    let value = value.trim();
    let length = value.chars().count();

    if !(PRODUCT_SLUG_MIN_LENGTH..=PRODUCT_SLUG_MAX_LENGTH).contains(&length) {
        return Err(garde::Error::new("product slug has an invalid length"));
    }

    if !SLUG_REGEX.is_match(value) {
        return Err(garde::Error::new("product slug has an invalid format"));
    }

    Ok(())
}

pub fn validate_product_description(field: &NullableField<String>, _: &()) -> garde::Result {
    if let NullableField::Value(value) = field
        && value.trim().chars().count() > PRODUCT_DESCRIPTION_MAX_LENGTH
    {
        return Err(garde::Error::new("product description is too long"));
    }

    Ok(())
}

pub fn validate_optional_product_attribute_value(field: &Option<String>, _: &()) -> garde::Result {
    if let Some(value) = field {
        let length = value.trim().chars().count();

        if !(1..=PRODUCT_ATTRIBUTE_VALUE_MAX_LENGTH).contains(&length) {
            return Err(garde::Error::new(
                "product attribute value has an invalid length",
            ));
        }
    }

    Ok(())
}

pub fn validate_product_attribute_values(
    field: &Vec<ProductAttributeValueRequest>,
    _: &(),
) -> garde::Result {
    let mut seen_attribute_ids = HashSet::new();

    for item in field {
        if !seen_attribute_ids.insert(item.attribute_id) {
            return Err(garde::Error::new("duplicate product attribute value"));
        }

        if item.option_id.is_some() == item.value.is_some() {
            return Err(garde::Error::new(
                "exactly one of option_id or value must be provided",
            ));
        }

        validate_optional_product_attribute_value(&item.value, &())?;
    }

    Ok(())
}

pub fn validate_product_price_minor<T>(field: &T, _: &()) -> garde::Result
where
    T: FieldValue<i64>,
{
    if field.as_optional_ref().is_some_and(|value| *value < 0) {
        return Err(garde::Error::new("product price cannot be negative"));
    }

    Ok(())
}

pub fn validate_product_stock_quantity<T>(field: &T, _: &()) -> garde::Result
where
    T: FieldValue<i64>,
{
    if field.as_optional_ref().is_some_and(|value| *value < 0) {
        return Err(garde::Error::new(
            "product stock quantity cannot be negative",
        ));
    }

    Ok(())
}

pub fn validate_product_currency<T>(field: &T, _: &()) -> garde::Result
where
    T: FieldValue<String>,
{
    if let Some(value) = field.as_optional_ref() {
        let value = value.trim();
        if value.len() != PRODUCT_CURRENCY_LENGTH
            || !value.bytes().all(|byte| byte.is_ascii_alphabetic())
        {
            return Err(garde::Error::new(
                "product currency must be a three-letter code",
            ));
        }
    }

    Ok(())
}

pub fn validate_product_images<T>(field: &T, _: &()) -> garde::Result
where
    T: FieldValue<Vec<ProductImageRequest>>,
{
    let Some(images) = field.as_optional_ref() else {
        return Ok(());
    };

    let mut seen_urls = HashSet::new();

    for image in images {
        let url = image.url.trim();
        let is_absolute = url.starts_with("https://") || url.starts_with("http://");
        let is_site_relative = url.starts_with('/') && !url.starts_with("//");

        if url.is_empty()
            || url.chars().count() > PRODUCT_IMAGE_URL_MAX_LENGTH
            || !(is_absolute || is_site_relative)
        {
            return Err(garde::Error::new("product image URL is invalid"));
        }

        if !seen_urls.insert(url) {
            return Err(garde::Error::new("duplicate product image URL"));
        }

        if image
            .alt_text
            .as_ref()
            .is_some_and(|alt| alt.trim().chars().count() > PRODUCT_IMAGE_ALT_MAX_LENGTH)
        {
            return Err(garde::Error::new("product image alt text is too long"));
        }
    }

    Ok(())
}

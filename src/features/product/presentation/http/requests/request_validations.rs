use std::collections::HashSet;

use crate::{
    features::product::{
        constraints::{
            PRODUCT_ATTRIBUTE_VALUE_MAX_LENGTH, PRODUCT_DESCRIPTION_MAX_LENGTH,
            PRODUCT_SLUG_MAX_LENGTH, PRODUCT_SLUG_MIN_LENGTH, PRODUCT_TITLE_EN_MAX_LENGTH,
            PRODUCT_TITLE_EN_MIN_LENGTH, PRODUCT_TITLE_FA_MAX_LENGTH, PRODUCT_TITLE_FA_MIN_LENGTH,
        },
        presentation::requests::ProductAttributeValueRequest,
    },
    shared::{
        http::request::fields::{FieldValue, NullableField},
        validation::patterns::SLUG_REGEX,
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

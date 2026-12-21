use crate::{
    features::category::constraints::{
        CATEGORY_SLUG_MAX_LENGTH, CATEGORY_SLUG_MIN_LENGTH, CATEGORY_TITLE_EN_MAX_LENGTH,
        CATEGORY_TITLE_EN_MIN_LENGTH, CATEGORY_TITLE_FA_MAX_LENGTH, CATEGORY_TITLE_FA_MIN_LENGTH,
        DESCRIPTION_MAX_LENGTH,
    },
    shared::{
        http::request::fields::{FieldValue, NullableField},
        validation::patterns::SLUG_REGEX,
    },
};

pub fn validate_category_title_fa<T>(field: &T, _: &()) -> garde::Result
where
    T: FieldValue<String>,
{
    let Some(value) = field.as_optional_ref() else {
        return Ok(());
    };

    let value = value.trim();
    let length = value.chars().count();

    if !(CATEGORY_TITLE_FA_MIN_LENGTH..=CATEGORY_TITLE_FA_MAX_LENGTH).contains(&length) {
        return Err(garde::Error::new("category name has an invalid length"));
    }

    Ok(())
}

pub fn validate_category_title_en<T>(field: &T, _: &()) -> garde::Result
where
    T: FieldValue<String>,
{
    let Some(value) = field.as_optional_ref() else {
        return Ok(());
    };

    let value = value.trim();
    let length = value.chars().count();

    if !(CATEGORY_TITLE_EN_MIN_LENGTH..=CATEGORY_TITLE_EN_MAX_LENGTH).contains(&length) {
        return Err(garde::Error::new("category name has an invalid length"));
    }

    Ok(())
}

pub fn validate_category_slug<T>(field: &T, _: &()) -> garde::Result
where
    T: FieldValue<String>,
{
    let Some(value) = field.as_optional_ref() else {
        return Ok(());
    };

    let value = value.trim();
    let length = value.chars().count();

    if !(CATEGORY_SLUG_MIN_LENGTH..=CATEGORY_SLUG_MAX_LENGTH).contains(&length) {
        return Err(garde::Error::new("category slug has an invalid length"));
    }

    if !SLUG_REGEX.is_match(value) {
        return Err(garde::Error::new("category slug has an invalid format"));
    }

    Ok(())
}

pub fn validate_category_description(field: &NullableField<String>, _: &()) -> garde::Result {
    if let NullableField::Value(value) = field
        && value.trim().chars().count() > DESCRIPTION_MAX_LENGTH
    {
        return Err(garde::Error::new("category description is too long"));
    }

    Ok(())
}

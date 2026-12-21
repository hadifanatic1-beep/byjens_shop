use super::attribute_option_title_error::AttributeOptionTitleError;

pub(super) const MAX_OPTION_TITLE_LENGTH: usize = 100;

pub(super) fn normalize_option_title(
    value: impl Into<String>,
) -> Result<String, AttributeOptionTitleError> {
    let value = value.into();
    let value = value.trim();

    if value.is_empty() {
        return Err(AttributeOptionTitleError::Empty);
    }

    if value.chars().count() > MAX_OPTION_TITLE_LENGTH {
        return Err(AttributeOptionTitleError::TooLong);
    }

    Ok(value.to_owned())
}

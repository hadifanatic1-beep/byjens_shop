use crate::features::attribute::domain::value_objects::AttributeTitleError;

pub(super) const MAX_TITLE_LENGTH: usize = 100;

pub(super) fn normalize_title(value: impl Into<String>) -> Result<String, AttributeTitleError> {
    let value = value.into();
    let value = value.trim();

    if value.is_empty() {
        return Err(AttributeTitleError::Empty);
    }

    if value.chars().count() > MAX_TITLE_LENGTH {
        return Err(AttributeTitleError::TooLong);
    }

    Ok(value.to_owned())
}

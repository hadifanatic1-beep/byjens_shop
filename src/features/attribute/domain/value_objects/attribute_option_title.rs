const MAX_OPTION_TITLE_LENGTH: usize = 100;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AttributeOptionTitleEn(String);

impl AttributeOptionTitleEn {
    pub fn new(value: impl Into<String>) -> Result<Self, AttributeOptionTitleError> {
        normalize_option_title(value).map(Self)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AttributeOptionTitleFa(String);

impl AttributeOptionTitleFa {
    pub fn new(value: impl Into<String>) -> Result<Self, AttributeOptionTitleError> {
        normalize_option_title(value).map(Self)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AttributeOptionTitleError {
    #[error("Attribute option title cannot be empty")]
    Empty,

    #[error("Attribute option title cannot exceed 100 characters")]
    TooLong,
}

fn normalize_option_title(value: impl Into<String>) -> Result<String, AttributeOptionTitleError> {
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

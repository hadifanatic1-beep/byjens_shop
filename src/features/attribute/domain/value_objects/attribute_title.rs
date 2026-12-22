use std::fmt;

const MAX_TITLE_LENGTH: usize = 100;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AttributeTitleEn(String);

impl AttributeTitleEn {
    pub fn new(value: impl Into<String>) -> Result<Self, AttributeTitleError> {
        normalize_title(value).map(Self)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for AttributeTitleEn {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AttributeTitleFa(String);

impl AttributeTitleFa {
    pub fn new(value: impl Into<String>) -> Result<Self, AttributeTitleError> {
        normalize_title(value).map(Self)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for AttributeTitleFa {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AttributeTitleError {
    #[error("Attribute title cannot be empty")]
    Empty,

    #[error("Attribute title cannot exceed 100 characters")]
    TooLong,
}

fn normalize_title(value: impl Into<String>) -> Result<String, AttributeTitleError> {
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

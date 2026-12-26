use std::fmt;

const MAX_TITLE_LENGTH: usize = 100;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ProductTypeTitleEn(String);

impl ProductTypeTitleEn {
    pub fn new(value: impl Into<String>) -> Result<Self, ProductTypeTitleError> {
        normalize_title(value).map(Self)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ProductTypeTitleEn {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ProductTypeTitleFa(String);

impl ProductTypeTitleFa {
    pub fn new(value: impl Into<String>) -> Result<Self, ProductTypeTitleError> {
        normalize_title(value).map(Self)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ProductTypeTitleFa {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ProductTypeTitleError {
    #[error("Product type title cannot be empty")]
    Empty,

    #[error("Product type title cannot exceed 100 characters")]
    TooLong,
}

fn normalize_title(value: impl Into<String>) -> Result<String, ProductTypeTitleError> {
    let value = value.into();
    let value = value.trim();

    if value.is_empty() {
        return Err(ProductTypeTitleError::Empty);
    }

    if value.chars().count() > MAX_TITLE_LENGTH {
        return Err(ProductTypeTitleError::TooLong);
    }

    Ok(value.to_owned())
}

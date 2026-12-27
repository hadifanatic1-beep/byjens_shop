use std::fmt;

const MAX_LENGTH: usize = 16;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AttributeUnit(String);

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AttributeUnitError {
    #[error("Attribute unit cannot be empty")]
    Empty,

    #[error("Attribute unit cannot exceed 16 characters")]
    TooLong,

    #[error("Attribute unit contains invalid characters")]
    InvalidFormat,
}

impl AttributeUnit {
    pub fn new(value: impl Into<String>) -> Result<Self, AttributeUnitError> {
        let value = value.into();
        let value = value.trim();

        if value.is_empty() {
            return Err(AttributeUnitError::Empty);
        }

        if value.chars().count() > MAX_LENGTH {
            return Err(AttributeUnitError::TooLong);
        }

        if value.chars().any(|ch| ch.is_control()) {
            return Err(AttributeUnitError::InvalidFormat);
        }

        Ok(Self(value.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for AttributeUnit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

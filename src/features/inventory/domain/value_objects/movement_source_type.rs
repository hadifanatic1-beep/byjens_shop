use thiserror::Error;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum MovementSourceTypeError {
    #[error(
        "Movement source type must be a lowercase snake_case identifier of at most 48 characters"
    )]
    InvalidFormat,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MovementSourceType(String);

impl MovementSourceType {
    pub fn new(value: impl Into<String>) -> Result<Self, MovementSourceTypeError> {
        let value = value.into();
        let valid = !value.is_empty()
            && value.len() <= 48
            && value.as_bytes()[0].is_ascii_lowercase()
            && value
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
            && !value.ends_with('_')
            && !value.contains("__");
        if !valid {
            return Err(MovementSourceTypeError::InvalidFormat);
        }
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

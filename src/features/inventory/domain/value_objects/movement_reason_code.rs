use thiserror::Error;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum MovementReasonCodeError {
    #[error(
        "Movement reason code must be a lowercase snake_case identifier of at most 32 characters"
    )]
    InvalidFormat,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MovementReasonCode(String);

impl MovementReasonCode {
    pub fn new(value: impl Into<String>) -> Result<Self, MovementReasonCodeError> {
        let value = value.into();
        let valid = !value.is_empty()
            && value.len() <= 32
            && value.as_bytes()[0].is_ascii_lowercase()
            && value
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
            && !value.ends_with('_')
            && !value.contains("__");
        if !valid {
            return Err(MovementReasonCodeError::InvalidFormat);
        }
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

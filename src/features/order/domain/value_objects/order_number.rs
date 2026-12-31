use std::fmt::{Display, Formatter, Result};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct OrderNumber(String);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OrderNumberError {
    Empty,
    TooLong { max: usize },
    InvalidFormat,
}

impl Display for OrderNumberError {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        match self {
            Self::Empty => write!(f, "order number cannot be empty"),
            Self::TooLong { max } => {
                write!(f, "order number cannot exceed {max} characters")
            }
            Self::InvalidFormat => write!(
                f,
                "order number must use uppercase ASCII letters, digits, and hyphens"
            ),
        }
    }
}

impl std::error::Error for OrderNumberError {}

impl OrderNumber {
    pub const MAX_LENGTH: usize = 32;

    pub fn new(value: impl Into<String>) -> std::result::Result<Self, OrderNumberError> {
        let value = value.into();
        let value = value.trim();

        if value.is_empty() {
            return Err(OrderNumberError::Empty);
        }
        if value.len() > Self::MAX_LENGTH {
            return Err(OrderNumberError::TooLong {
                max: Self::MAX_LENGTH,
            });
        }
        if !value
            .bytes()
            .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'-')
            || value.starts_with('-')
            || value.ends_with('-')
            || value.contains("--")
        {
            return Err(OrderNumberError::InvalidFormat);
        }

        Ok(Self(value.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Display for OrderNumber {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        f.write_str(&self.0)
    }
}

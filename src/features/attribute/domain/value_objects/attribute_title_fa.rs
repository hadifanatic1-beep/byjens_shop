use std::fmt;

use super::attribute_title_rules::normalize_title;
use crate::features::attribute::domain::value_objects::AttributeTitleError;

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

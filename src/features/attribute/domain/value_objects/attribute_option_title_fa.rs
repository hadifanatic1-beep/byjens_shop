use super::attribute_option_title_error::AttributeOptionTitleError;
use super::attribute_option_title_rules::normalize_option_title;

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

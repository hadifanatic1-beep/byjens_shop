#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AttributeDataType {
    Text,
    Number,
    Boolean,
    Select,
    MultiSelect,
}

impl AttributeDataType {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Number => "number",
            Self::Boolean => "boolean",
            Self::Select => "select",
            Self::MultiSelect => "multi_select",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "text" => Some(Self::Text),
            "number" => Some(Self::Number),
            "boolean" => Some(Self::Boolean),
            "select" => Some(Self::Select),
            "multi_select" => Some(Self::MultiSelect),
            _ => None,
        }
    }

    pub const fn supports_options(self) -> bool {
        matches!(self, Self::Select | Self::MultiSelect)
    }

    pub const fn is_multiple(self) -> bool {
        matches!(self, Self::MultiSelect)
    }

    pub const fn supports_unit(self) -> bool {
        matches!(self, Self::Number)
    }
}

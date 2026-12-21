#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AttributeOptionTitleError {
    #[error("Attribute option title cannot be empty")]
    Empty,

    #[error("Attribute option title cannot exceed 100 characters")]
    TooLong,
}

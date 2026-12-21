#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AttributeTitleError {
    #[error("Attribute title cannot be empty")]
    Empty,

    #[error("Attribute title cannot exceed 100 characters")]
    TooLong,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CodeError {
    Empty,
    TooLong,
    InvalidFormat,
}

const MAX_CODE_LENGTH: usize = 100;

pub(super) fn normalize_code(value: impl Into<String>) -> Result<String, CodeError> {
    let value = value.into().trim().to_ascii_lowercase();

    if value.is_empty() {
        return Err(CodeError::Empty);
    }

    if value.len() > MAX_CODE_LENGTH {
        return Err(CodeError::TooLong);
    }

    let valid = value
        .bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');

    if !valid || value.starts_with('-') || value.ends_with('-') || value.contains("--") {
        return Err(CodeError::InvalidFormat);
    }

    Ok(value)
}

/// A lazily initialized, compiled regular expression used to validate slugs and codes.
///
/// Ensures the value contains only lowercase ASCII letters and digits,
/// with single hyphens allowed between segments.
///
/// Valid examples: "electronics", "mobile-phones", "category-123".
/// Invalid examples: "Electronics", "mobile--phones", "-category", "category-".
pub static SLUG_REGEX: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
    regex::Regex::new(r"^[a-z0-9]+(?:-[a-z0-9]+)*$").expect("Invalid slug regex")
});

/// Why code normalization failed.
///
/// Shared by the features whose machine codes follow the same rules
/// (attribute codes, product type codes, ...). Each feature maps this
/// onto its own value-object error type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodeNormalizationError {
    Empty,
    TooLong,
    InvalidFormat,
}

/// Normalizes a machine code to its canonical kebab-case form: trims
/// surrounding whitespace, lowercases ASCII letters, and requires
/// segments of lowercase letters and digits separated by single
/// hyphens.
///
/// Fails when the normalized value is empty, longer than
/// `max_length` bytes, or not kebab-case.
pub fn normalize_code(
    value: impl Into<String>,
    max_length: usize,
) -> Result<String, CodeNormalizationError> {
    let value = value.into().trim().to_ascii_lowercase();

    if value.is_empty() {
        return Err(CodeNormalizationError::Empty);
    }

    if value.len() > max_length {
        return Err(CodeNormalizationError::TooLong);
    }

    let valid = value
        .bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');

    if !valid || value.starts_with('-') || value.ends_with('-') || value.contains("--") {
        return Err(CodeNormalizationError::InvalidFormat);
    }

    Ok(value)
}

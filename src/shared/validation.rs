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

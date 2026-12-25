use crate::features::product::constraints::{
    PRODUCT_IMAGE_ALT_MAX_LENGTH, PRODUCT_IMAGE_URL_MAX_LENGTH,
};

use super::error::ProductError;

/// One image attached to a product. Images are ordered by their position
/// in `Product::images` — the persistence layer stores that position as
/// `sort_order`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProductImage {
    url: String,
    alt_text: Option<String>,
}

impl ProductImage {
    pub fn new(
        url: impl Into<String>,
        alt_text: Option<String>,
    ) -> Result<Self, ProductError> {
        let url = url.into().trim().to_owned();

        let is_absolute = url.starts_with("https://") || url.starts_with("http://");
        let is_site_relative = url.starts_with('/') && !url.starts_with("//");

        if url.is_empty()
            || url.chars().count() > PRODUCT_IMAGE_URL_MAX_LENGTH
            || !(is_absolute || is_site_relative)
        {
            return Err(ProductError::InvalidImageUrl);
        }

        let alt_text = alt_text
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty());

        if alt_text
            .as_ref()
            .is_some_and(|value| value.chars().count() > PRODUCT_IMAGE_ALT_MAX_LENGTH)
        {
            return Err(ProductError::ImageAltTooLong {
                max: PRODUCT_IMAGE_ALT_MAX_LENGTH,
            });
        }

        Ok(Self { url, alt_text })
    }

    pub fn url(&self) -> &str {
        &self.url
    }

    pub fn alt_text(&self) -> Option<&str> {
        self.alt_text.as_deref()
    }
}

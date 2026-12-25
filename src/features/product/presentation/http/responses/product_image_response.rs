use serde::Serialize;

use crate::features::product::domain::ProductImage;

#[derive(Debug, Serialize)]
pub struct ProductImageResponse {
    pub url: String,
    pub alt_text: Option<String>,
}

impl From<&ProductImage> for ProductImageResponse {
    fn from(image: &ProductImage) -> Self {
        Self {
            url: image.url().to_owned(),
            alt_text: image.alt_text().map(str::to_owned),
        }
    }
}

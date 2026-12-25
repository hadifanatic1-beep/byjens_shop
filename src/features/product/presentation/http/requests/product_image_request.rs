use serde::Deserialize;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ProductImageRequest {
    pub url: String,

    #[serde(default)]
    pub alt_text: Option<String>,
}

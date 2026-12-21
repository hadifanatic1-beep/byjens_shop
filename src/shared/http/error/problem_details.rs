use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct ProblemDetails {
    #[serde(rename = "type")]
    pub type_uri: String,

    pub title: String,
    pub status: u16,
    pub detail: String,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub instance: Option<String>,

    // RFC 9457 allows custom extension members.
    pub code: String,
}

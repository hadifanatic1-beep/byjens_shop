use chrono::{DateTime, Utc};
use serde::Serialize;
use uuid::Uuid;

use crate::features::attribute::domain::{Attribute, AttributeOption};

#[derive(Debug, Serialize)]
pub struct AttributeOptionResponse {
    pub id: Uuid,
    pub code: String,
    pub title_fa: String,
    pub title_en: String,
    pub sort_order: i32,
    pub is_active: bool,
}

impl From<AttributeOption> for AttributeOptionResponse {
    fn from(option: AttributeOption) -> Self {
        Self {
            id: option.id().value(),
            code: option.code().as_str().to_owned(),
            title_fa: option.title_fa().as_str().to_owned(),
            title_en: option.title_en().as_str().to_owned(),
            sort_order: option.sort_order(),
            is_active: option.is_active(),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct AttributeResponse {
    pub id: Uuid,
    pub code: String,
    pub title_fa: String,
    pub title_en: String,
    pub description: Option<String>,
    pub data_type: String,
    pub unit: Option<String>,
    pub status: String,
    pub options: Vec<AttributeOptionResponse>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<Attribute> for AttributeResponse {
    fn from(attribute: Attribute) -> Self {
        Self {
            id: attribute.id().value(),
            code: attribute.code().as_str().to_owned(),
            title_fa: attribute.title_fa().as_str().to_owned(),
            title_en: attribute.title_en().as_str().to_owned(),
            description: attribute.description().map(str::to_owned),
            data_type: attribute.data_type().as_str().to_owned(),
            unit: attribute.unit().map(|unit| unit.as_str().to_owned()),
            status: attribute.status().as_str().to_owned(),
            options: attribute
                .options()
                .iter()
                .cloned()
                .map(AttributeOptionResponse::from)
                .collect(),
            created_at: attribute.created_at(),
            updated_at: attribute.updated_at(),
        }
    }
}

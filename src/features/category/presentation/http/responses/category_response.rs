use serde::Serialize;
use uuid::Uuid;

use crate::features::category::domain::{Category, CategoryId};

#[derive(Debug, Serialize)]
pub struct CategoryResponse {
    pub id: Uuid,
    pub title_fa: String,
    pub title_en: String,
    pub slug: String,
    pub description: Option<String>,
    pub sort: i32,
    pub parent_id: Option<Uuid>,
}

impl From<Category> for CategoryResponse {
    fn from(category: Category) -> Self {
        Self {
            id: category.id().value(),
            title_fa: category.title_fa().as_str().to_owned(),
            title_en: category.title_en().as_str().to_owned(),
            slug: category.slug().as_str().to_owned(),
            description: category.description().map(str::to_owned),
            sort: category.sort().value(),
            parent_id: category.parent_id().map(CategoryId::value),
        }
    }
}

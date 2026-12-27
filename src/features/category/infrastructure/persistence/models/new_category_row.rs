use diesel::Insertable;
use uuid::Uuid;

use crate::features::category::domain::Category;

#[derive(Debug, Insertable)]
#[diesel(table_name = crate::schema::categories)]
pub struct NewCategoryRow {
    pub id: Uuid,
    pub title_fa: String,
    pub title_en: String,
    pub slug: String,
    pub description: Option<String>,
    pub parent_id: Option<Uuid>,
    pub sort: i32,
    pub product_type_id: Option<Uuid>,
}

impl From<&Category> for NewCategoryRow {
    fn from(category: &Category) -> Self {
        Self {
            id: category.id().value(),
            title_fa: category.title_fa().as_str().to_string(),
            title_en: category.title_en().as_str().to_string(),
            slug: category.slug().as_str().to_string(),
            description: category.description().map(str::to_string),
            parent_id: category.parent_id().map(|id| id.value()),
            sort: category.sort().value(),
            product_type_id: category.product_type_id().map(|id| id.value()),
        }
    }
}

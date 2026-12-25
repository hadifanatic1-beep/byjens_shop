use diesel::Insertable;
use uuid::Uuid;

use crate::features::product::domain::ProductImage;

#[derive(Debug, Clone, Insertable)]
#[diesel(table_name = crate::schema::product_images)]
pub struct NewProductImageRow {
    pub id: Uuid,
    pub product_id: Uuid,
    pub url: String,
    pub alt_text: Option<String>,
    pub sort_order: i32,
}

impl NewProductImageRow {
    pub fn for_product(product_id: Uuid, image: &ProductImage, index: usize) -> Self {
        Self {
            id: Uuid::new_v4(),
            product_id,
            url: image.url().to_owned(),
            alt_text: image.alt_text().map(str::to_owned),
            // `sort_order` is constrained to be positive; positions are
            // 1-based to match attribute options.
            sort_order: (index + 1) as i32,
        }
    }
}

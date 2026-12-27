use crate::features::category::domain::{
    Category, CategoryError, CategoryId, CategorySlug, CategorySort, CategoryTitleEn,
    CategoryTitleFa,
};

pub(super) fn create_category() -> Category {
    Category::create(
        "الکترونیک",
        "Electronics",
        "electronics",
        Some("Electronic products".to_string()),
        1,
        None,
        None,
    )
    .unwrap()
}

pub(super) fn create_category_with_parent(parent_id: Option<CategoryId>) -> Category {
    Category::create("موبایل", "Mobile", "mobile", None, 1, parent_id, None).unwrap()
}

pub(super) fn reconstitute_category(
    id: CategoryId,
    title_fa: &str,
    title_en: &str,
    slug: &str,
    sort: i32,
    parent_id: Option<CategoryId>,
) -> Result<Category, CategoryError> {
    Category::reconstitute(
        id,
        CategoryTitleFa::new(title_fa)?,
        CategoryTitleEn::new(title_en)?,
        CategorySlug::new(slug)?,
        None,
        CategorySort::new(sort),
        parent_id,
        None,
        chrono::Utc::now(),
        chrono::Utc::now(),
    )
}

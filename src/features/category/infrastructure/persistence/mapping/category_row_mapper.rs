use crate::features::category::{
    application::ports::CategoryRepositoryError,
    domain::{Category, CategoryId, CategorySlug, CategorySort, CategoryTitleEn, CategoryTitleFa},
    infrastructure::persistence::models::{CategoryRow, CategoryTreeRow},
};
use crate::shared::kernel::ProductTypeId;

impl TryFrom<CategoryRow> for Category {
    type Error = CategoryRepositoryError;

    fn try_from(row: CategoryRow) -> Result<Self, Self::Error> {
        let title_fa = CategoryTitleFa::new(row.title_fa)
            .map_err(|error| CategoryRepositoryError::InvalidStoredData(error.to_string()))?;

        let title_en = CategoryTitleEn::new(row.title_en)
            .map_err(|error| CategoryRepositoryError::InvalidStoredData(error.to_string()))?;

        let slug = CategorySlug::new(row.slug)
            .map_err(|error| CategoryRepositoryError::InvalidStoredData(error.to_string()))?;

        Category::reconstitute(
            CategoryId::from_uuid(row.id),
            title_fa,
            title_en,
            slug,
            row.description,
            CategorySort::new(row.sort),
            row.parent_id.map(CategoryId::from_uuid),
            row.product_type_id.map(ProductTypeId::from_uuid),
            row.created_at,
            row.updated_at,
        )
        .map_err(|error| CategoryRepositoryError::InvalidStoredData(error.to_string()))
    }
}

impl TryFrom<CategoryTreeRow> for Category {
    type Error = CategoryRepositoryError;

    fn try_from(row: CategoryTreeRow) -> Result<Self, Self::Error> {
        let title_fa = CategoryTitleFa::new(row.title_fa)
            .map_err(|error| CategoryRepositoryError::InvalidStoredData(error.to_string()))?;

        let title_en = CategoryTitleEn::new(row.title_en)
            .map_err(|error| CategoryRepositoryError::InvalidStoredData(error.to_string()))?;

        let slug = CategorySlug::new(row.slug)
            .map_err(|error| CategoryRepositoryError::InvalidStoredData(error.to_string()))?;

        Category::reconstitute(
            CategoryId::from_uuid(row.id),
            title_fa,
            title_en,
            slug,
            row.description,
            CategorySort::new(row.sort),
            row.parent_id.map(CategoryId::from_uuid),
            // The tree query does not load product types.
            None,
            row.created_at,
            row.updated_at,
        )
        .map_err(|error| CategoryRepositoryError::InvalidStoredData(error.to_string()))
    }
}

pub fn map_category_row(row: CategoryRow) -> Result<Category, CategoryRepositoryError> {
    Category::try_from(row)
}

pub fn map_tree_rows_to_categories(
    rows: Vec<CategoryTreeRow>,
) -> Result<Vec<Category>, CategoryRepositoryError> {
    rows.into_iter().map(Category::try_from).collect()
}

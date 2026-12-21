use crate::features::product::{
    application::ports::ProductRepositoryError,
    domain::{Product, ProductId, ProductSlug, ProductTitleEn, ProductTitleFa},
    infrastructure::persistence::models::ProductRow,
};

impl TryFrom<ProductRow> for Product {
    type Error = ProductRepositoryError;

    fn try_from(row: ProductRow) -> Result<Self, Self::Error> {
        let title_fa = ProductTitleFa::new(row.title_fa)
            .map_err(|error| ProductRepositoryError::InvalidStoredData(error.to_string()))?;

        let title_en = ProductTitleEn::new(row.title_en)
            .map_err(|error| ProductRepositoryError::InvalidStoredData(error.to_string()))?;

        let slug = ProductSlug::new(row.slug)
            .map_err(|error| ProductRepositoryError::InvalidStoredData(error.to_string()))?;

        Ok(Product::reconstitute(
            ProductId::from_uuid(row.id),
            title_fa,
            title_en,
            slug,
            row.description,
            row.created_at,
            row.updated_at,
        ))
    }
}

pub fn map_product_row(row: ProductRow) -> Result<Product, ProductRepositoryError> {
    Product::try_from(row)
}

pub fn map_product_rows(rows: Vec<ProductRow>) -> Result<Vec<Product>, ProductRepositoryError> {
    rows.into_iter().map(Product::try_from).collect()
}

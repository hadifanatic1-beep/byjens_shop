use std::sync::Arc;

use thiserror::Error;

use crate::features::category::{
    application::{
        CategoryAttributeDetails, CategoryRepository, CategoryRepositoryError, ProductTypeCatalog,
        ProductTypeCatalogError,
    },
    domain::CategoryId,
};

pub struct GetCategoryAttributes {
    repository: Arc<dyn CategoryRepository>,
    product_type_catalog: Arc<dyn ProductTypeCatalog>,
}

impl GetCategoryAttributes {
    pub fn new(
        repository: Arc<dyn CategoryRepository>,
        product_type_catalog: Arc<dyn ProductTypeCatalog>,
    ) -> Self {
        Self {
            repository,
            product_type_catalog,
        }
    }

    /// Returns the attributes a category's products are expected to
    /// carry: the attributes linked to the category's product type.
    /// A category without a product type has no filter attributes.
    pub async fn execute(
        &self,
        category_id: CategoryId,
    ) -> Result<Vec<CategoryAttributeDetails>, GetCategoryAttributesError> {
        let category = self
            .repository
            .find_by_id(category_id)
            .await
            .map_err(GetCategoryAttributesError::Unexpected)?
            .ok_or(GetCategoryAttributesError::CategoryNotFound)?;

        let Some(product_type_id) = category.product_type_id() else {
            return Ok(Vec::new());
        };

        let attributes = self
            .product_type_catalog
            .list_product_type_attributes(product_type_id)
            .await
            .map_err(GetCategoryAttributesError::CatalogUnavailable)?;

        Ok(attributes)
    }
}

#[derive(Debug, Error)]
pub enum GetCategoryAttributesError {
    #[error("Category not found")]
    CategoryNotFound,

    #[error("Unexpected error while loading category")]
    Unexpected(#[source] CategoryRepositoryError),

    #[error("Failed to load category attributes")]
    CatalogUnavailable(#[source] ProductTypeCatalogError),
}

#[cfg(test)]
mod tests {
    use mockall::predicate::eq;

    use super::*;
    use crate::{
        features::category::{
            application::{MockCategoryRepository, MockProductTypeCatalog},
            domain::Category,
        },
        shared::kernel::ProductTypeId,
    };

    fn category(product_type_id: Option<ProductTypeId>) -> Category {
        Category::create(
            "الکترونیک",
            "Electronics",
            "electronics",
            None,
            1,
            None,
            product_type_id,
        )
        .unwrap()
    }

    #[tokio::test]
    async fn should_return_empty_list_when_category_has_no_product_type() {
        let category = category(None);
        let category_id = category.id();

        let mut repository = MockCategoryRepository::new();
        repository
            .expect_find_by_id()
            .with(eq(category_id))
            .times(1)
            .returning(move |_| Ok(Some(category.clone())));

        let use_case = GetCategoryAttributes::new(
            Arc::new(repository),
            Arc::new(MockProductTypeCatalog::new()),
        );

        let result = use_case.execute(category_id).await;

        assert_eq!(result.unwrap(), Vec::new());
    }

    #[tokio::test]
    async fn should_return_product_type_attributes_when_category_has_one() {
        let product_type_id = ProductTypeId::new();
        let category = category(Some(product_type_id));
        let category_id = category.id();

        let mut repository = MockCategoryRepository::new();
        repository
            .expect_find_by_id()
            .with(eq(category_id))
            .times(1)
            .returning(move |_| Ok(Some(category.clone())));

        let mut catalog = MockProductTypeCatalog::new();
        catalog
            .expect_list_product_type_attributes()
            .with(eq(product_type_id))
            .times(1)
            .returning(|_| {
                Ok(vec![CategoryAttributeDetails {
                    attribute_id: crate::shared::kernel::AttributeId::new(),
                    code: "color".to_owned(),
                    title_fa: "رنگ".to_owned(),
                    title_en: "Color".to_owned(),
                    data_type: "select".to_owned(),
                    unit: None,
                    options: Vec::new(),
                }])
            });

        let use_case = GetCategoryAttributes::new(Arc::new(repository), Arc::new(catalog));

        let result = use_case.execute(category_id).await.unwrap();

        assert_eq!(result.len(), 1);
        assert_eq!(result[0].code, "color");
    }

    #[tokio::test]
    async fn should_return_category_not_found_when_category_does_not_exist() {
        let mut repository = MockCategoryRepository::new();
        repository
            .expect_find_by_id()
            .times(1)
            .returning(|_| Ok(None));

        let use_case = GetCategoryAttributes::new(
            Arc::new(repository),
            Arc::new(MockProductTypeCatalog::new()),
        );

        let result = use_case.execute(CategoryId::new()).await;

        assert!(matches!(
            result,
            Err(GetCategoryAttributesError::CategoryNotFound)
        ));
    }
}

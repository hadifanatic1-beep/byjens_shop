use std::sync::Arc;

use thiserror::Error;

use crate::{
    features::product_type::application::{
        ports::{
            AttributeCatalog, AttributeCatalogError, ProductTypeRepository,
            ProductTypeRepositoryError,
        },
        read_models::ProductTypeAttributeDetails,
    },
    shared::kernel::ProductTypeId,
};

#[derive(Debug, Error)]
pub enum ListProductTypeAttributesError {
    #[error("Product type was not found")]
    ProductTypeNotFound,

    #[error("Failed to load attribute details")]
    AttributeCatalogUnavailable(#[source] AttributeCatalogError),

    #[error(transparent)]
    Repository(#[from] ProductTypeRepositoryError),
}

pub struct ListProductTypeAttributes {
    repository: Arc<dyn ProductTypeRepository>,
    attribute_catalog: Arc<dyn AttributeCatalog>,
}

impl ListProductTypeAttributes {
    pub fn new(
        repository: Arc<dyn ProductTypeRepository>,
        attribute_catalog: Arc<dyn AttributeCatalog>,
    ) -> Self {
        Self {
            repository,
            attribute_catalog,
        }
    }

    pub async fn execute(
        &self,
        product_type_id: ProductTypeId,
    ) -> Result<Vec<ProductTypeAttributeDetails>, ListProductTypeAttributesError> {
        self.repository
            .find_by_id(product_type_id)
            .await?
            .ok_or(ListProductTypeAttributesError::ProductTypeNotFound)?;

        let attribute_ids = self.repository.list_attribute_ids(product_type_id).await?;

        if attribute_ids.is_empty() {
            return Ok(Vec::new());
        }

        let details = self
            .attribute_catalog
            .attribute_details(&attribute_ids)
            .await
            .map_err(ListProductTypeAttributesError::AttributeCatalogUnavailable)?;

        Ok(attribute_ids
            .into_iter()
            .filter_map(|attribute_id| {
                details
                    .get(&attribute_id)
                    .map(|details| ProductTypeAttributeDetails {
                        attribute_id,
                        code: details.code.clone(),
                        title_fa: details.title_fa.clone(),
                        title_en: details.title_en.clone(),
                        data_type: details.data_type.clone(),
                        unit: details.unit.clone(),
                    })
            })
            .collect())
    }
}

use std::sync::Arc;

use async_trait::async_trait;

use crate::{
    features::{
        attribute::application::ports::{AttributeReadRepository, AttributeReadRepositoryError},
        category::application::ports::{
            CategoryAttributeDetails, CategoryAttributeOptionDetails, ProductTypeCatalog,
            ProductTypeCatalogError,
        },
        product_type::application::ports::{
            ProductTypeReadRepository, ProductTypeReadRepositoryError,
        },
    },
    shared::kernel::{AttributeId, ProductTypeId},
};

/// Adapts the product type and attribute read repositories to the
/// category feature's `ProductTypeCatalog` port: existence of a
/// product type, and the display details of its linked attributes.
pub struct ProductTypeCatalogAdapter {
    product_type_read_repository: Arc<dyn ProductTypeReadRepository>,
    attribute_read_repository: Arc<dyn AttributeReadRepository>,
}

impl ProductTypeCatalogAdapter {
    pub fn new(
        product_type_read_repository: Arc<dyn ProductTypeReadRepository>,
        attribute_read_repository: Arc<dyn AttributeReadRepository>,
    ) -> Self {
        Self {
            product_type_read_repository,
            attribute_read_repository,
        }
    }
}

fn map_product_type_error(error: ProductTypeReadRepositoryError) -> ProductTypeCatalogError {
    match error {
        ProductTypeReadRepositoryError::InvalidStoredData(_) => {
            ProductTypeCatalogError::InvalidResponse
        }
        other => ProductTypeCatalogError::Storage(other.to_string()),
    }
}

fn map_attribute_error(error: AttributeReadRepositoryError) -> ProductTypeCatalogError {
    match error {
        AttributeReadRepositoryError::InvalidStoredData(_) => {
            ProductTypeCatalogError::InvalidResponse
        }
        other => ProductTypeCatalogError::Storage(other.to_string()),
    }
}

#[async_trait]
impl ProductTypeCatalog for ProductTypeCatalogAdapter {
    async fn product_type_exists(
        &self,
        product_type_id: ProductTypeId,
    ) -> Result<bool, ProductTypeCatalogError> {
        let snapshot = self
            .product_type_read_repository
            .find_snapshot(product_type_id)
            .await
            .map_err(map_product_type_error)?;

        Ok(snapshot.is_some())
    }

    async fn list_product_type_attributes(
        &self,
        product_type_id: ProductTypeId,
    ) -> Result<Vec<CategoryAttributeDetails>, ProductTypeCatalogError> {
        let snapshot = self
            .product_type_read_repository
            .find_snapshot(product_type_id)
            .await
            .map_err(map_product_type_error)?;

        let Some(snapshot) = snapshot else {
            return Ok(Vec::new());
        };

        let attribute_ids: Vec<AttributeId> = snapshot
            .attributes
            .into_iter()
            .map(|link| link.attribute_id)
            .collect();

        if attribute_ids.is_empty() {
            return Ok(Vec::new());
        }

        let details = self
            .attribute_read_repository
            .find_details_by_ids(&attribute_ids)
            .await
            .map_err(map_attribute_error)?;

        let mut attributes: Vec<CategoryAttributeDetails> = attribute_ids
            .into_iter()
            .filter_map(|attribute_id| {
                details
                    .get(&attribute_id)
                    .map(|details| CategoryAttributeDetails {
                        attribute_id,
                        code: details.code.clone(),
                        title_fa: details.title_fa.clone(),
                        title_en: details.title_en.clone(),
                        data_type: details.data_type.as_str().to_owned(),
                        unit: details.unit.clone(),
                        options: details
                            .options
                            .iter()
                            .map(|option| CategoryAttributeOptionDetails {
                                id: option.id,
                                code: option.code.clone(),
                                title_fa: option.title_fa.clone(),
                                title_en: option.title_en.clone(),
                            })
                            .collect(),
                    })
            })
            .collect();

        attributes.sort_by(|left, right| left.code.cmp(&right.code));

        Ok(attributes)
    }
}

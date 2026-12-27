use std::sync::Arc;

use async_trait::async_trait;

use crate::{
    features::{
        category::application::ports::{ProductTypeCatalog, ProductTypeCatalogError},
        product_type::application::ports::{
            ProductTypeReadRepository, ProductTypeReadRepositoryError,
        },
    },
    shared::kernel::{AttributeId, ProductTypeId},
};

/// Adapts the product type read repository to the category feature's
/// `ProductTypeCatalog` port: existence of a product type and the
/// ids of its links (used only for one-time filter seeding; the
/// association never determines storefront filters).
pub struct ProductTypeCatalogAdapter {
    product_type_read_repository: Arc<dyn ProductTypeReadRepository>,
}

impl ProductTypeCatalogAdapter {
    pub fn new(product_type_read_repository: Arc<dyn ProductTypeReadRepository>) -> Self {
        Self {
            product_type_read_repository,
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

    async fn product_type_attribute_ids(
        &self,
        product_type_id: ProductTypeId,
    ) -> Result<Vec<AttributeId>, ProductTypeCatalogError> {
        let snapshot = self
            .product_type_read_repository
            .find_snapshot(product_type_id)
            .await
            .map_err(map_product_type_error)?;

        Ok(snapshot
            .map(|snapshot| {
                snapshot
                    .attributes
                    .into_iter()
                    .map(|link| link.attribute_id)
                    .collect()
            })
            .unwrap_or_default())
    }
}

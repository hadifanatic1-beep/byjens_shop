use std::sync::Arc;

use async_trait::async_trait;

use crate::{
    features::{
        product::application::ports::{
            ProductTypeAttributeLink, ProductTypeCatalog, ProductTypeCatalogError,
            ProductTypeSnapshot, ProductTypeStatus as CatalogProductTypeStatus,
        },
        product_type::{
            application::ports::{ProductTypeReadRepository, ProductTypeReadRepositoryError},
            domain::ProductTypeStatus,
        },
    },
    shared::kernel::ProductTypeId,
};

/// Adapts the product type read repository to the product feature's
/// `ProductTypeCatalog` port.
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

#[async_trait]
impl ProductTypeCatalog for ProductTypeCatalogAdapter {
    async fn product_type_snapshot(
        &self,
        product_type_id: ProductTypeId,
    ) -> Result<Option<ProductTypeSnapshot>, ProductTypeCatalogError> {
        let snapshot = self
            .product_type_read_repository
            .find_snapshot(product_type_id)
            .await
            .map_err(|error| match error {
                ProductTypeReadRepositoryError::InvalidStoredData(_) => {
                    ProductTypeCatalogError::InvalidResponse
                }
                other => ProductTypeCatalogError::Storage(other.to_string()),
            })?;

        Ok(snapshot.map(|snapshot| ProductTypeSnapshot {
            status: match snapshot.status {
                ProductTypeStatus::Draft => CatalogProductTypeStatus::Draft,
                ProductTypeStatus::Active => CatalogProductTypeStatus::Active,
                ProductTypeStatus::Archived => CatalogProductTypeStatus::Archived,
            },
            attributes: snapshot
                .attributes
                .into_iter()
                .map(|link| ProductTypeAttributeLink {
                    attribute_id: link.attribute_id,
                    is_required: link.is_required,
                    is_variant_axis: link.is_variant_axis,
                })
                .collect(),
        }))
    }
}

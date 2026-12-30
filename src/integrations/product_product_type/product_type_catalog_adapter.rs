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
            // `AxisConfigVersionId` is the shared-kernel
            // `ProductTypeAxisConfigVersionId` re-exported by the
            // product type domain, so the id passes through as-is.
            current_axis_config_version_id: snapshot.current_axis_config_version_id,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::{
        features::product_type::{
            application::{
                ports::MockProductTypeReadRepository,
                read_models::{
                    ProductTypeAttributeLink as ReadProductTypeAttributeLink,
                    ProductTypeSnapshot as ReadProductTypeSnapshot,
                },
            },
            domain::AxisConfigVersionId,
        },
        shared::kernel::{AttributeId, ProductTypeAxisConfigVersionId},
    };

    fn active_read_snapshot(
        current_axis_config_version_id: Option<AxisConfigVersionId>,
    ) -> ReadProductTypeSnapshot {
        ReadProductTypeSnapshot {
            status: ProductTypeStatus::Active,
            attributes: vec![],
            current_axis_config_version_id,
        }
    }

    #[tokio::test]
    async fn adapter_maps_current_axis_config_version_id() {
        let version_id = AxisConfigVersionId::new();
        let mut read_repository = MockProductTypeReadRepository::new();
        read_repository
            .expect_find_snapshot()
            .times(1)
            .returning(move |_| Ok(Some(active_read_snapshot(Some(version_id)))));

        let adapter = ProductTypeCatalogAdapter::new(Arc::new(read_repository));
        let snapshot = adapter
            .product_type_snapshot(ProductTypeId::new())
            .await
            .expect("snapshot loads")
            .expect("snapshot exists");

        assert_eq!(
            snapshot.current_axis_config_version_id,
            Some(ProductTypeAxisConfigVersionId::from_uuid(
                version_id.value()
            ))
        );
    }

    #[tokio::test]
    async fn adapter_represents_missing_published_version_explicitly() {
        let mut read_repository = MockProductTypeReadRepository::new();
        read_repository
            .expect_find_snapshot()
            .times(1)
            .returning(|_| Ok(Some(active_read_snapshot(None))));

        let adapter = ProductTypeCatalogAdapter::new(Arc::new(read_repository));
        let snapshot = adapter
            .product_type_snapshot(ProductTypeId::new())
            .await
            .expect("snapshot loads")
            .expect("snapshot exists");

        assert_eq!(
            snapshot.current_axis_config_version_id, None,
            "a type that never published a version must not be given an invented id"
        );
    }

    #[tokio::test]
    async fn adapter_maps_invalid_stored_data_to_invalid_response() {
        let mut read_repository = MockProductTypeReadRepository::new();
        read_repository
            .expect_find_snapshot()
            .times(1)
            .returning(|_| {
                Err(ProductTypeReadRepositoryError::InvalidStoredData(
                    "unknown status".to_owned(),
                ))
            });

        let adapter = ProductTypeCatalogAdapter::new(Arc::new(read_repository));
        let error = adapter
            .product_type_snapshot(ProductTypeId::new())
            .await
            .expect_err("invalid stored data fails");

        assert!(matches!(error, ProductTypeCatalogError::InvalidResponse));
    }

    #[tokio::test]
    async fn adapter_maps_storage_errors_to_storage() {
        let mut read_repository = MockProductTypeReadRepository::new();
        read_repository
            .expect_find_snapshot()
            .times(1)
            .returning(|_| {
                Err(ProductTypeReadRepositoryError::Storage(Box::new(
                    std::io::Error::other("db unavailable"),
                )))
            });

        let adapter = ProductTypeCatalogAdapter::new(Arc::new(read_repository));
        let error = adapter
            .product_type_snapshot(ProductTypeId::new())
            .await
            .expect_err("storage failure fails");

        assert!(matches!(error, ProductTypeCatalogError::Storage(_)));
    }

    #[tokio::test]
    async fn adapter_maps_attribute_links() {
        let attribute_id = AttributeId::new();
        let mut read_repository = MockProductTypeReadRepository::new();
        read_repository
            .expect_find_snapshot()
            .times(1)
            .returning(move |_| {
                Ok(Some(ReadProductTypeSnapshot {
                    status: ProductTypeStatus::Active,
                    attributes: vec![ReadProductTypeAttributeLink {
                        attribute_id,
                        is_required: true,
                        is_variant_axis: false,
                    }],
                    current_axis_config_version_id: Some(AxisConfigVersionId::new()),
                }))
            });

        let adapter = ProductTypeCatalogAdapter::new(Arc::new(read_repository));
        let snapshot = adapter
            .product_type_snapshot(ProductTypeId::new())
            .await
            .expect("snapshot loads")
            .expect("snapshot exists");

        assert_eq!(
            snapshot.attributes,
            vec![ProductTypeAttributeLink {
                attribute_id,
                is_required: true,
                is_variant_axis: false,
            }]
        );
    }
}

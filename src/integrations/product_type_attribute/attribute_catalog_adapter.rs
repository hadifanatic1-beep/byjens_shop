use std::{collections::HashMap, sync::Arc};

use async_trait::async_trait;

use crate::{
    features::{
        attribute::{
            application::ports::{AttributeReadRepository, AttributeReadRepositoryError},
            domain::AttributeStatus as DomainAttributeStatus,
        },
        product_type::application::ports::{
            AttributeCatalog, AttributeCatalogDetails, AttributeCatalogError,
            AttributeCatalogSnapshot, AttributeCatalogStatus,
        },
    },
    shared::kernel::AttributeId,
};

/// Anti-corruption adapter between Product type's outbound port and
/// Attribute's read repository. Kept outside both features at the
/// composition boundary.
pub struct ProductTypeAttributeCatalogAdapter {
    read_repository: Arc<dyn AttributeReadRepository>,
}

impl ProductTypeAttributeCatalogAdapter {
    pub fn new(read_repository: Arc<dyn AttributeReadRepository>) -> Self {
        Self { read_repository }
    }

    fn map_error(error: AttributeReadRepositoryError) -> AttributeCatalogError {
        match error {
            AttributeReadRepositoryError::Storage(source) => AttributeCatalogError::Storage(source),
            AttributeReadRepositoryError::InvalidStoredData(_) => {
                AttributeCatalogError::InvalidResponse
            }
        }
    }
}

#[async_trait]
impl AttributeCatalog for ProductTypeAttributeCatalogAdapter {
    async fn attribute_snapshot(
        &self,
        attribute_id: AttributeId,
    ) -> Result<Option<AttributeCatalogSnapshot>, AttributeCatalogError> {
        let snapshots = self
            .read_repository
            .find_validation_snapshots(&[attribute_id])
            .await
            .map_err(Self::map_error)?;

        Ok(snapshots
            .get(&attribute_id)
            .map(|snapshot| AttributeCatalogSnapshot {
                status: match snapshot.status {
                    DomainAttributeStatus::Draft => AttributeCatalogStatus::Draft,
                    DomainAttributeStatus::Active => AttributeCatalogStatus::Active,
                    DomainAttributeStatus::Archived => AttributeCatalogStatus::Archived,
                },
                data_type: snapshot.data_type.as_str().to_owned(),
            }))
    }

    async fn attribute_snapshots(
        &self,
        attribute_ids: &[AttributeId],
    ) -> Result<HashMap<AttributeId, AttributeCatalogSnapshot>, AttributeCatalogError> {
        let snapshots = self
            .read_repository
            .find_validation_snapshots(attribute_ids)
            .await
            .map_err(Self::map_error)?;

        Ok(snapshots
            .into_iter()
            .map(|(id, snapshot)| {
                (
                    id,
                    AttributeCatalogSnapshot {
                        status: match snapshot.status {
                            DomainAttributeStatus::Draft => AttributeCatalogStatus::Draft,
                            DomainAttributeStatus::Active => AttributeCatalogStatus::Active,
                            DomainAttributeStatus::Archived => AttributeCatalogStatus::Archived,
                        },
                        data_type: snapshot.data_type.as_str().to_owned(),
                    },
                )
            })
            .collect())
    }

    async fn attribute_details(
        &self,
        attribute_ids: &[AttributeId],
    ) -> Result<HashMap<AttributeId, AttributeCatalogDetails>, AttributeCatalogError> {
        let details = self
            .read_repository
            .find_details_by_ids(attribute_ids)
            .await
            .map_err(Self::map_error)?;

        Ok(details
            .into_iter()
            .map(|(id, details)| {
                (
                    id,
                    AttributeCatalogDetails {
                        code: details.code,
                        title_fa: details.title_fa,
                        title_en: details.title_en,
                        data_type: details.data_type.as_str().to_owned(),
                        unit: details.unit,
                    },
                )
            })
            .collect())
    }
}

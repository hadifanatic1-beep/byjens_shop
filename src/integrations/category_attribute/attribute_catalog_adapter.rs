use std::{collections::HashMap, sync::Arc};

use async_trait::async_trait;

use crate::{
    features::{
        attribute::{
            application::ports::{AttributeReadRepository, AttributeReadRepositoryError},
            domain::AttributeStatus as DomainAttributeStatus,
        },
        category::application::ports::{
            AttributeCatalog, AttributeCatalogError, AttributeCatalogSnapshot,
            AttributeCatalogStatus, CategoryAttributeDetails, CategoryAttributeOptionDetails,
        },
    },
    shared::kernel::AttributeId,
};

/// Adapts the attribute read repository to the category feature's
/// `AttributeCatalog` port: lifecycle snapshots for config-time
/// validation, and the active-only storefront details contract for
/// rendering category filters.
pub struct CategoryAttributeCatalogAdapter {
    read_repository: Arc<dyn AttributeReadRepository>,
}

impl CategoryAttributeCatalogAdapter {
    pub fn new(read_repository: Arc<dyn AttributeReadRepository>) -> Self {
        Self { read_repository }
    }

    fn map_error(error: AttributeReadRepositoryError) -> AttributeCatalogError {
        match error {
            AttributeReadRepositoryError::Storage(source) => {
                AttributeCatalogError::Storage(source.to_string())
            }
            AttributeReadRepositoryError::InvalidStoredData(_) => {
                AttributeCatalogError::InvalidResponse
            }
        }
    }
}

#[async_trait]
impl AttributeCatalog for CategoryAttributeCatalogAdapter {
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

    async fn active_attribute_details(
        &self,
        attribute_ids: &[AttributeId],
    ) -> Result<HashMap<AttributeId, CategoryAttributeDetails>, AttributeCatalogError> {
        let details = self
            .read_repository
            .find_active_details_by_ids(attribute_ids)
            .await
            .map_err(Self::map_error)?;

        Ok(details
            .into_iter()
            .map(|(id, details)| {
                (
                    id,
                    CategoryAttributeDetails {
                        attribute_id: id,
                        code: details.code,
                        title_fa: details.title_fa,
                        title_en: details.title_en,
                        data_type: details.data_type.as_str().to_owned(),
                        unit: details.unit,
                        options: details
                            .options
                            .into_iter()
                            .map(|option| CategoryAttributeOptionDetails {
                                id: option.id,
                                code: option.code,
                                title_fa: option.title_fa,
                                title_en: option.title_en,
                            })
                            .collect(),
                    },
                )
            })
            .collect())
    }
}

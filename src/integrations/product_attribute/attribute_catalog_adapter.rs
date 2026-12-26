use std::{collections::HashMap, sync::Arc};

use async_trait::async_trait;

use crate::{
    features::{
        attribute::application::{
            AttributeValueCandidate as AttributeCandidate, AttributeValueValidator,
            ports::{AttributeReadRepository, AttributeReadRepositoryError},
        },
        product::application::ports::{
            AttributeCatalog, AttributeCatalogDetails, AttributeCatalogError,
            AttributeCatalogOptionDetails, AttributeValueCandidate, AttributeValueRejection,
            ValidatedAttributeValue,
        },
    },
    shared::kernel::AttributeId,
};

/// Anti-corruption adapter between Product's outbound port and Attribute's
/// application capability. Kept outside both features at the composition boundary.
pub struct AttributeCatalogAdapter {
    validator: Arc<AttributeValueValidator>,
    read_repository: Arc<dyn AttributeReadRepository>,
}

impl AttributeCatalogAdapter {
    pub fn new(
        validator: Arc<AttributeValueValidator>,
        read_repository: Arc<dyn AttributeReadRepository>,
    ) -> Self {
        Self {
            validator,
            read_repository,
        }
    }

    fn to_attribute_candidate(candidate: AttributeValueCandidate) -> AttributeCandidate {
        match candidate {
            AttributeValueCandidate::OptionValue(id) => AttributeCandidate::OptionValue(id),
            AttributeValueCandidate::FreeValue(value) => AttributeCandidate::FreeValue(value),
        }
    }

    fn from_attribute_result(
        result: Result<
            crate::features::attribute::application::ValidatedAttributeValue,
            crate::features::attribute::application::AttributeValueRejection,
        >,
    ) -> Result<ValidatedAttributeValue, AttributeValueRejection> {
        result.map(|value| match value {
            crate::features::attribute::application::ValidatedAttributeValue::OptionValue(id) => {
                ValidatedAttributeValue::OptionValue(id)
            }
            crate::features::attribute::application::ValidatedAttributeValue::FreeValue(value) => {
                ValidatedAttributeValue::FreeValue(value)
            }
        }).map_err(|rejection| match rejection {
            crate::features::attribute::application::AttributeValueRejection::AttributeNotFound => AttributeValueRejection::AttributeNotFound,
            crate::features::attribute::application::AttributeValueRejection::AttributeNotActive => AttributeValueRejection::AttributeNotActive,
            crate::features::attribute::application::AttributeValueRejection::AttributeOptionNotFound => AttributeValueRejection::AttributeOptionNotFound,
            crate::features::attribute::application::AttributeValueRejection::AttributeOptionNotActive => AttributeValueRejection::AttributeOptionNotActive,
            crate::features::attribute::application::AttributeValueRejection::OptionsNotSupported => AttributeValueRejection::OptionsNotSupported,
            crate::features::attribute::application::AttributeValueRejection::MultiSelectNotSupported => AttributeValueRejection::MultiSelectNotSupported,
            crate::features::attribute::application::AttributeValueRejection::OptionRequired => AttributeValueRejection::OptionRequired,
            crate::features::attribute::application::AttributeValueRejection::InvalidValue => AttributeValueRejection::InvalidValue,
        })
    }
}

#[async_trait]
impl AttributeCatalog for AttributeCatalogAdapter {
    async fn validate_attribute_value(
        &self,
        attribute_id: AttributeId,
        candidate: AttributeValueCandidate,
    ) -> Result<ValidatedAttributeValue, AttributeCatalogError> {
        let result = self
            .validator
            .validate(attribute_id, Self::to_attribute_candidate(candidate))
            .await
            .map_err(|error| match error {
                crate::features::attribute::application::AttributeValueValidationError::Read(
                    source,
                ) => AttributeCatalogError::Storage(Box::new(source)),
            })?;
        Self::from_attribute_result(result).map_err(AttributeCatalogError::Rejected)
    }

    async fn validate_attribute_values(
        &self,
        candidates: Vec<(AttributeId, AttributeValueCandidate)>,
    ) -> Result<Vec<Result<ValidatedAttributeValue, AttributeValueRejection>>, AttributeCatalogError>
    {
        let candidates = candidates
            .into_iter()
            .map(|(id, candidate)| (id, Self::to_attribute_candidate(candidate)))
            .collect();
        let results =
            self.validator
                .validate_many(candidates)
                .await
                .map_err(|error| {
                    match error {
                crate::features::attribute::application::AttributeValueValidationError::Read(
                    source,
                ) => AttributeCatalogError::Storage(Box::new(source)),
            }
                })?;
        Ok(results
            .into_iter()
            .map(Self::from_attribute_result)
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
            .map_err(|error| match error {
                AttributeReadRepositoryError::Storage(source) => {
                    AttributeCatalogError::Storage(source)
                }
                AttributeReadRepositoryError::InvalidStoredData(_) => {
                    AttributeCatalogError::InvalidResponse
                }
            })?;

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
                        options: details
                            .options
                            .into_iter()
                            .map(|option| AttributeCatalogOptionDetails {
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

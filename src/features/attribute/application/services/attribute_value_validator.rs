use std::collections::HashSet;
use std::sync::Arc;

use thiserror::Error;

use crate::features::attribute::{
    application::{
        ports::{AttributeReadRepository, AttributeReadRepositoryError},
        read_models::AttributeValidationSnapshot,
    },
    domain::{AttributeDataType, AttributeId, AttributeOptionId, AttributeStatus},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AttributeValueCandidate {
    OptionValue(AttributeOptionId),
    FreeValue(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValidatedAttributeValue {
    OptionValue(AttributeOptionId),
    FreeValue(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum AttributeValueRejection {
    #[error("Attribute was not found")]
    AttributeNotFound,
    #[error("Attribute is not active")]
    AttributeNotActive,
    #[error("Attribute option was not found for this attribute")]
    AttributeOptionNotFound,
    #[error("Attribute option is not active")]
    AttributeOptionNotActive,
    #[error("Attribute does not support options")]
    OptionsNotSupported,
    #[error("Multi-select attributes are not operationally supported")]
    MultiSelectNotSupported,
    #[error("Attribute requires an option value")]
    OptionRequired,
    #[error("Invalid attribute value for this attribute")]
    InvalidValue,
}

#[derive(Debug, Error)]
pub enum AttributeValueValidationError {
    #[error(transparent)]
    Read(#[from] AttributeReadRepositoryError),
}

/// Attribute-owned application capability used by the integration adapter.
/// It loads all snapshots in one read operation and returns results in input order.
pub struct AttributeValueValidator {
    repository: Arc<dyn AttributeReadRepository>,
}

impl AttributeValueValidator {
    pub fn new(repository: Arc<dyn AttributeReadRepository>) -> Self {
        Self { repository }
    }

    pub async fn validate_many(
        &self,
        candidates: Vec<(AttributeId, AttributeValueCandidate)>,
    ) -> Result<
        Vec<Result<ValidatedAttributeValue, AttributeValueRejection>>,
        AttributeValueValidationError,
    > {
        let ids: Vec<_> = candidates
            .iter()
            .map(|(id, _)| *id)
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();
        let snapshots = self.repository.find_validation_snapshots(&ids).await?;

        Ok(candidates
            .into_iter()
            .map(|(id, candidate)| validate_attribute_value(snapshots.get(&id), candidate))
            .collect())
    }

    pub async fn validate(
        &self,
        attribute_id: AttributeId,
        candidate: AttributeValueCandidate,
    ) -> Result<
        Result<ValidatedAttributeValue, AttributeValueRejection>,
        AttributeValueValidationError,
    > {
        let mut results = self.validate_many(vec![(attribute_id, candidate)]).await?;
        Ok(results.remove(0))
    }
}

pub fn validate_attribute_value(
    attribute: Option<&AttributeValidationSnapshot>,
    candidate: AttributeValueCandidate,
) -> Result<ValidatedAttributeValue, AttributeValueRejection> {
    let attribute = attribute.ok_or(AttributeValueRejection::AttributeNotFound)?;

    if attribute.status != AttributeStatus::Active {
        return Err(AttributeValueRejection::AttributeNotActive);
    }
    if attribute.data_type.is_multiple() {
        return Err(AttributeValueRejection::MultiSelectNotSupported);
    }

    match candidate {
        AttributeValueCandidate::OptionValue(option_id) => {
            if !attribute.data_type.supports_options() {
                return Err(AttributeValueRejection::OptionsNotSupported);
            }
            let option = attribute
                .options
                .iter()
                .find(|option| option.id == option_id)
                .ok_or(AttributeValueRejection::AttributeOptionNotFound)?;
            if !option.is_active {
                return Err(AttributeValueRejection::AttributeOptionNotActive);
            }
            Ok(ValidatedAttributeValue::OptionValue(option_id))
        }
        AttributeValueCandidate::FreeValue(value) => {
            if attribute.data_type.supports_options() {
                return Err(AttributeValueRejection::OptionRequired);
            }
            let value = match attribute.data_type {
                AttributeDataType::Number => {
                    let parsed: f64 = value
                        .trim()
                        .parse()
                        .map_err(|_| AttributeValueRejection::InvalidValue)?;
                    if !parsed.is_finite() {
                        return Err(AttributeValueRejection::InvalidValue);
                    }
                    value
                }
                AttributeDataType::Boolean => {
                    let parsed: bool = value
                        .trim()
                        .to_ascii_lowercase()
                        .parse()
                        .map_err(|_| AttributeValueRejection::InvalidValue)?;
                    parsed.to_string()
                }
                _ => value,
            };
            Ok(ValidatedAttributeValue::FreeValue(value))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::attribute::application::read_models::{
        AttributeValidationOption, AttributeValidationSnapshot,
    };

    fn snapshot(
        data_type: AttributeDataType,
        options: Vec<AttributeValidationOption>,
    ) -> AttributeValidationSnapshot {
        AttributeValidationSnapshot {
            attribute_id: AttributeId::new(),
            status: AttributeStatus::Active,
            data_type,
            options,
        }
    }

    #[test]
    fn normalizes_boolean_value() {
        let result = validate_attribute_value(
            Some(&snapshot(AttributeDataType::Boolean, vec![])),
            AttributeValueCandidate::FreeValue(" TRUE ".into()),
        );
        assert_eq!(
            result,
            Ok(ValidatedAttributeValue::FreeValue("true".into()))
        );
    }

    #[test]
    fn rejects_multi_select() {
        let id = AttributeOptionId::new();
        let snapshot = snapshot(
            AttributeDataType::MultiSelect,
            vec![AttributeValidationOption {
                id,
                is_active: true,
            }],
        );
        assert_eq!(
            validate_attribute_value(Some(&snapshot), AttributeValueCandidate::OptionValue(id)),
            Err(AttributeValueRejection::MultiSelectNotSupported)
        );
    }
}

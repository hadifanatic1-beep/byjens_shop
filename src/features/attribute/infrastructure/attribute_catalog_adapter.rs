use std::sync::Arc;

use async_trait::async_trait;

use crate::features::{
    attribute::{
        application::{
            attribute_value_validation::{
                AttributeValueCandidate as AttributeCandidate,
                AttributeValueRejection as AttributeRejection, AttributeValueValidationError,
                ValidatedAttributeValue as AttributeValidatedValue, validate_attribute_value,
            },
            ports::AttributeRepository,
        },
        domain::AttributeId,
    },
    product::application::ports::{
        AttributeCatalog, AttributeCatalogError, AttributeValueCandidate, AttributeValueRejection,
        ValidatedAttributeValue,
    },
};

/// Implements the product-defined `AttributeCatalog` port on the
/// attribute side.
///
/// The attribute feature answers product's validation query here: all
/// decisions are made by the attribute application's validator, and
/// this adapter only translates between the product port's contract
/// types and the attribute validator's types. Product never sees the
/// `Attribute` aggregate or this feature's repository port.
pub struct AttributeCatalogAdapter {
    attribute_repository: Arc<dyn AttributeRepository>,
}

impl AttributeCatalogAdapter {
    pub fn new(attribute_repository: Arc<dyn AttributeRepository>) -> Self {
        Self {
            attribute_repository,
        }
    }
}

#[async_trait]
impl AttributeCatalog for AttributeCatalogAdapter {
    async fn validate_attribute_value(
        &self,
        attribute_id: AttributeId,
        candidate: AttributeValueCandidate,
    ) -> Result<ValidatedAttributeValue, AttributeCatalogError> {
        let candidate = match candidate {
            AttributeValueCandidate::Option(option_id) => AttributeCandidate::Option(option_id),
            AttributeValueCandidate::FreeValue(value) => AttributeCandidate::FreeValue(value),
        };

        validate_attribute_value(self.attribute_repository.as_ref(), attribute_id, candidate)
            .await
            .map(|validated| match validated {
                AttributeValidatedValue::Option(option_id) => {
                    ValidatedAttributeValue::Option(option_id)
                }
                AttributeValidatedValue::FreeValue(value) => {
                    ValidatedAttributeValue::FreeValue(value)
                }
            })
            .map_err(|error| match error {
                AttributeValueValidationError::Rejected(rejection) => {
                    AttributeCatalogError::Rejected(match rejection {
                        AttributeRejection::AttributeNotFound => {
                            AttributeValueRejection::AttributeNotFound
                        }
                        AttributeRejection::AttributeNotActive => {
                            AttributeValueRejection::AttributeNotActive
                        }
                        AttributeRejection::AttributeOptionNotFound => {
                            AttributeValueRejection::AttributeOptionNotFound
                        }
                        AttributeRejection::AttributeOptionNotActive => {
                            AttributeValueRejection::AttributeOptionNotActive
                        }
                        AttributeRejection::OptionsNotSupported => {
                            AttributeValueRejection::OptionsNotSupported
                        }
                        AttributeRejection::OptionRequired => {
                            AttributeValueRejection::OptionRequired
                        }
                        AttributeRejection::InvalidValue => AttributeValueRejection::InvalidValue,
                    })
                }
                AttributeValueValidationError::Unexpected(error) => {
                    AttributeCatalogError::Storage(Box::new(error))
                }
            })
    }
}

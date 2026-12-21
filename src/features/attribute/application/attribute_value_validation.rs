use thiserror::Error;

use crate::features::attribute::{
    application::ports::{AttributeRepository, AttributeRepositoryError},
    domain::{AttributeDataType, AttributeId, AttributeOptionId, AttributeStatus},
};

/// A value offered for an attribute, before validation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AttributeValueCandidate {
    Option(AttributeOptionId),
    FreeValue(String),
}

/// A value that passed validation, in normalized form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValidatedAttributeValue {
    Option(AttributeOptionId),
    FreeValue(String),
}

/// Why a candidate was rejected. These are attribute rules; consumers
/// only translate them into their own errors.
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

    #[error("Attribute requires an option value")]
    OptionRequired,

    #[error("Invalid attribute value for this attribute")]
    InvalidValue,
}

#[derive(Debug, Error)]
pub enum AttributeValueValidationError {
    #[error(transparent)]
    Rejected(#[from] AttributeValueRejection),

    #[error("Unexpected error while loading attribute")]
    Unexpected(#[source] AttributeRepositoryError),
}

/// Validates a candidate value against the attribute aggregate.
///
/// Rules, in order:
/// - the attribute must exist and be active;
/// - an option candidate requires an options-based attribute and an
///   existing, active option of that attribute;
/// - a free-form candidate requires a non-option attribute and must
///   match its data type (`number` must parse as a finite number,
///   `boolean` must be `true`/`false`); the returned free value is
///   normalized (booleans become `true`/`false`).
pub async fn validate_attribute_value(
    attribute_repository: &dyn AttributeRepository,
    attribute_id: AttributeId,
    candidate: AttributeValueCandidate,
) -> Result<ValidatedAttributeValue, AttributeValueValidationError> {
    let attribute = attribute_repository
        .find_by_id(attribute_id)
        .await
        .map_err(AttributeValueValidationError::Unexpected)?
        .ok_or(AttributeValueRejection::AttributeNotFound)?;

    if attribute.status() != AttributeStatus::Active {
        return Err(AttributeValueRejection::AttributeNotActive.into());
    }

    match candidate {
        AttributeValueCandidate::Option(option_id) => {
            if !attribute.data_type().supports_options() {
                return Err(AttributeValueRejection::OptionsNotSupported.into());
            }

            let option = attribute
                .options()
                .iter()
                .find(|option| option.id() == option_id)
                .ok_or(AttributeValueRejection::AttributeOptionNotFound)?;

            if !option.is_active() {
                return Err(AttributeValueRejection::AttributeOptionNotActive.into());
            }

            Ok(ValidatedAttributeValue::Option(option_id))
        }
        AttributeValueCandidate::FreeValue(value) => {
            if attribute.data_type().supports_options() {
                return Err(AttributeValueRejection::OptionRequired.into());
            }

            let value = match attribute.data_type() {
                AttributeDataType::Number => {
                    let parsed: f64 = value
                        .trim()
                        .parse()
                        .map_err(|_| AttributeValueRejection::InvalidValue)?;

                    if !parsed.is_finite() {
                        return Err(AttributeValueRejection::InvalidValue.into());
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
    use chrono::Utc;
    use mockall::predicate::eq;

    use super::*;
    use crate::features::attribute::{
        application::MockAttributeRepository,
        domain::{
            Attribute, AttributeCode, AttributeOptionCode, AttributeOptionTitleEn,
            AttributeOptionTitleFa, AttributeTitleEn, AttributeTitleFa,
        },
    };

    fn attribute(data_type: AttributeDataType) -> Attribute {
        let now = Utc::now();

        let mut attribute = Attribute::create(
            AttributeId::new(),
            AttributeCode::new("test-attribute").unwrap(),
            AttributeTitleFa::new("ویژگی آزمایشی").unwrap(),
            AttributeTitleEn::new("Test Attribute").unwrap(),
            None,
            data_type,
            None,
            now,
        )
        .unwrap();

        attribute.activate(now).unwrap();
        attribute
    }

    fn select_attribute_with_inactive_option() -> (Attribute, AttributeOptionId) {
        let now = Utc::now();

        let mut attribute = Attribute::create(
            AttributeId::new(),
            AttributeCode::new("color").unwrap(),
            AttributeTitleFa::new("رنگ").unwrap(),
            AttributeTitleEn::new("Color").unwrap(),
            None,
            AttributeDataType::Select,
            None,
            now,
        )
        .unwrap();

        let active_option_id = AttributeOptionId::new();
        let inactive_option_id = AttributeOptionId::new();

        attribute
            .add_option(
                active_option_id,
                AttributeOptionCode::new("red").unwrap(),
                AttributeOptionTitleFa::new("قرمز").unwrap(),
                AttributeOptionTitleEn::new("Red").unwrap(),
                now,
            )
            .unwrap();

        attribute
            .add_option(
                inactive_option_id,
                AttributeOptionCode::new("blue").unwrap(),
                AttributeOptionTitleFa::new("آبی").unwrap(),
                AttributeOptionTitleEn::new("Blue").unwrap(),
                now,
            )
            .unwrap();

        attribute
            .deactivate_option(inactive_option_id, now)
            .unwrap();
        attribute.activate(now).unwrap();

        (attribute, inactive_option_id)
    }

    #[tokio::test]
    async fn should_normalize_boolean_value() {
        let attribute = attribute(AttributeDataType::Boolean);
        let attribute_id = attribute.id();

        let mut attribute_repository = MockAttributeRepository::new();

        attribute_repository
            .expect_find_by_id()
            .with(eq(attribute_id))
            .times(1)
            .returning(move |_| Ok(Some(attribute.clone())));

        let result = validate_attribute_value(
            &attribute_repository,
            attribute_id,
            AttributeValueCandidate::FreeValue(" TRUE ".to_owned()),
        )
        .await;

        assert_eq!(
            result.expect("Boolean value should be valid"),
            ValidatedAttributeValue::FreeValue("true".to_owned())
        );
    }

    #[tokio::test]
    async fn should_reject_non_numeric_number_value() {
        let attribute = attribute(AttributeDataType::Number);
        let attribute_id = attribute.id();

        let mut attribute_repository = MockAttributeRepository::new();

        attribute_repository
            .expect_find_by_id()
            .with(eq(attribute_id))
            .times(1)
            .returning(move |_| Ok(Some(attribute.clone())));

        let result = validate_attribute_value(
            &attribute_repository,
            attribute_id,
            AttributeValueCandidate::FreeValue("not-a-number".to_owned()),
        )
        .await;

        assert!(matches!(
            result,
            Err(AttributeValueValidationError::Rejected(
                AttributeValueRejection::InvalidValue
            ))
        ));
    }

    #[tokio::test]
    async fn should_reject_inactive_option() {
        let (attribute, inactive_option_id) = select_attribute_with_inactive_option();
        let attribute_id = attribute.id();

        let mut attribute_repository = MockAttributeRepository::new();

        attribute_repository
            .expect_find_by_id()
            .with(eq(attribute_id))
            .times(1)
            .returning(move |_| Ok(Some(attribute.clone())));

        let result = validate_attribute_value(
            &attribute_repository,
            attribute_id,
            AttributeValueCandidate::Option(inactive_option_id),
        )
        .await;

        assert!(matches!(
            result,
            Err(AttributeValueValidationError::Rejected(
                AttributeValueRejection::AttributeOptionNotActive
            ))
        ));
    }
}

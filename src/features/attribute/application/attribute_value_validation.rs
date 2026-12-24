use crate::{
    features::attribute::{
        application::read_models::AttributeValidationSnapshot,
        domain::{AttributeDataType, AttributeStatus},
    },
    shared::contracts::{
        AttributeValueCandidate, AttributeValueRejection, ValidatedAttributeValue,
    },
};

/// Validates a candidate value against the attribute snapshot loaded
/// through the attribute read port.
///
/// Rules, in order:
/// - the attribute must exist and be active;
/// - an option candidate requires an options-based attribute and an
///   existing, active option of that attribute;
/// - a free-form candidate requires a non-option attribute and must
///   match its data type (`number` must parse as a finite number,
///   `boolean` must be `true`/`false`); the returned free value is
///   normalized (booleans become `true`/`false`).
pub fn validate_attribute_value(
    attribute: Option<&AttributeValidationSnapshot>,
    candidate: AttributeValueCandidate,
) -> Result<ValidatedAttributeValue, AttributeValueRejection> {
    let attribute = attribute.ok_or(AttributeValueRejection::AttributeNotFound)?;

    if attribute.status != AttributeStatus::Active {
        return Err(AttributeValueRejection::AttributeNotActive);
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
                    let trimmed = value.trim();

                    let parsed: f64 = trimmed
                        .parse()
                        .map_err(|_| AttributeValueRejection::InvalidValue)?;

                    if !parsed.is_finite() {
                        return Err(AttributeValueRejection::InvalidValue);
                    }

                    // Storage keeps the raw text and requires it to be already
                    // trimmed (`value = btrim(value)`), so return the trimmed
                    // spelling instead of the caller's original string.
                    trimmed.to_owned()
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
    use crate::features::attribute::{
        application::read_models::AttributeValidationOption, domain::AttributeOptionId,
    };

    fn snapshot(
        data_type: AttributeDataType,
        options: Vec<AttributeValidationOption>,
    ) -> AttributeValidationSnapshot {
        AttributeValidationSnapshot {
            status: AttributeStatus::Active,
            data_type,
            options,
        }
    }

    fn option(is_active: bool) -> (AttributeOptionId, AttributeValidationOption) {
        let id = AttributeOptionId::new();
        (id, AttributeValidationOption { id, is_active })
    }

    #[tokio::test]
    async fn should_normalize_boolean_value() {
        let attribute = snapshot(AttributeDataType::Boolean, Vec::new());

        let result = validate_attribute_value(
            Some(&attribute),
            AttributeValueCandidate::FreeValue(" TRUE ".to_owned()),
        );

        assert_eq!(
            result,
            Ok(ValidatedAttributeValue::FreeValue("true".to_owned()))
        );
    }

    #[tokio::test]
    async fn should_reject_non_numeric_number_value() {
        let attribute = snapshot(AttributeDataType::Number, Vec::new());

        let result = validate_attribute_value(
            Some(&attribute),
            AttributeValueCandidate::FreeValue("not-a-number".to_owned()),
        );

        assert_eq!(result, Err(AttributeValueRejection::InvalidValue));
    }

    #[tokio::test]
    async fn should_reject_inactive_option() {
        let (_active_id, active_option) = option(true);
        let (inactive_option_id, inactive_option) = option(false);
        let attribute = snapshot(
            AttributeDataType::Select,
            vec![active_option, inactive_option],
        );

        let result = validate_attribute_value(
            Some(&attribute),
            AttributeValueCandidate::OptionValue(inactive_option_id),
        );

        assert_eq!(
            result,
            Err(AttributeValueRejection::AttributeOptionNotActive)
        );
    }

    #[tokio::test]
    async fn should_reject_unknown_attribute() {
        let result =
            validate_attribute_value(None, AttributeValueCandidate::FreeValue("value".to_owned()));

        assert_eq!(result, Err(AttributeValueRejection::AttributeNotFound));
    }
}

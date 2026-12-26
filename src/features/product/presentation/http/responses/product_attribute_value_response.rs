use serde::Serialize;
use uuid::Uuid;

use crate::features::product::{
    application::ports::AttributeCatalogDetails, domain::ProductAttributeValue,
};

/// The attribute this value belongs to, embedded so clients do not
/// need a second lookup (or a raw id) to make sense of the value.
#[derive(Debug, Serialize)]
pub struct ProductAttributeResponse {
    pub code: String,
    pub title_fa: String,
    pub title_en: String,
    pub data_type: String,
    pub unit: Option<String>,
}

/// The option this value selects, with its display data.
#[derive(Debug, Serialize)]
pub struct ProductAttributeOptionResponse {
    pub code: String,
    pub title_fa: String,
    pub title_en: String,
}

#[derive(Debug, Serialize)]
pub struct ProductAttributeValueResponse {
    pub attribute_id: Uuid,
    /// Attribute display details; `None` when the attribute no
    /// longer exists (the stored value is grandfathered).
    pub attribute: Option<ProductAttributeResponse>,
    pub option_id: Option<Uuid>,
    /// Selected option display details; `None` for free values and
    /// when the option no longer exists on the attribute.
    pub option: Option<ProductAttributeOptionResponse>,
    pub value: Option<String>,
}

impl ProductAttributeValueResponse {
    pub fn enriched(
        value: &ProductAttributeValue,
        details: Option<&AttributeCatalogDetails>,
    ) -> Self {
        let attribute = details.map(|details| ProductAttributeResponse {
            code: details.code.clone(),
            title_fa: details.title_fa.clone(),
            title_en: details.title_en.clone(),
            data_type: details.data_type.clone(),
            unit: details.unit.clone(),
        });

        let option = details.and_then(|details| {
            value.option_id().and_then(|option_id| {
                details
                    .options
                    .iter()
                    .find(|option| option.id == option_id)
                    .map(|option| ProductAttributeOptionResponse {
                        code: option.code.clone(),
                        title_fa: option.title_fa.clone(),
                        title_en: option.title_en.clone(),
                    })
            })
        });

        Self {
            attribute_id: value.attribute_id().value(),
            attribute,
            option_id: value.option_id().map(|option_id| option_id.value()),
            option,
            value: value.value().map(str::to_owned),
        }
    }
}

impl From<&ProductAttributeValue> for ProductAttributeValueResponse {
    fn from(value: &ProductAttributeValue) -> Self {
        Self::enriched(value, None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        features::product::application::ports::AttributeCatalogOptionDetails,
        shared::kernel::{AttributeId, AttributeOptionId},
    };

    fn select_details(option_id: AttributeOptionId) -> AttributeCatalogDetails {
        AttributeCatalogDetails {
            code: "color".to_owned(),
            title_fa: "رنگ".to_owned(),
            title_en: "Color".to_owned(),
            data_type: "select".to_owned(),
            unit: None,
            options: vec![AttributeCatalogOptionDetails {
                id: option_id,
                code: "red".to_owned(),
                title_fa: "قرمز".to_owned(),
                title_en: "Red".to_owned(),
            }],
        }
    }

    #[test]
    fn enriched_option_value_includes_attribute_and_option_details() {
        let attribute_id = AttributeId::new();
        let option_id = AttributeOptionId::new();
        let value =
            ProductAttributeValue::reconstitute(attribute_id, Some(option_id), None).unwrap();
        let details = select_details(option_id);

        let response = ProductAttributeValueResponse::enriched(&value, Some(&details));

        assert_eq!(response.attribute_id, attribute_id.value());
        assert_eq!(response.option_id, Some(option_id.value()));
        assert!(response.value.is_none());

        let attribute = response.attribute.expect("attribute details present");
        assert_eq!(attribute.code, "color");
        assert_eq!(attribute.title_en, "Color");
        assert_eq!(attribute.data_type, "select");
        assert!(attribute.unit.is_none());

        let option = response.option.expect("option details present");
        assert_eq!(option.code, "red");
        assert_eq!(option.title_en, "Red");
    }

    #[test]
    fn enriched_free_value_keeps_value_and_has_no_option() {
        let attribute_id = AttributeId::new();
        let value = ProductAttributeValue::reconstitute(
            attribute_id,
            None,
            Some("18 months".to_owned()),
        )
        .unwrap();
        let details = AttributeCatalogDetails {
            code: "warranty".to_owned(),
            title_fa: "گارانتی".to_owned(),
            title_en: "Warranty".to_owned(),
            data_type: "text".to_owned(),
            unit: None,
            options: Vec::new(),
        };

        let response = ProductAttributeValueResponse::enriched(&value, Some(&details));

        assert!(response.option.is_none());
        assert_eq!(response.value.as_deref(), Some("18 months"));
        assert_eq!(
            response.attribute.expect("attribute details present").code,
            "warranty"
        );
    }

    #[test]
    fn enriched_unknown_option_keeps_attribute_but_not_option_details() {
        let attribute_id = AttributeId::new();
        let stored_option_id = AttributeOptionId::new();
        let value =
            ProductAttributeValue::reconstitute(attribute_id, Some(stored_option_id), None)
                .unwrap();
        let details = select_details(AttributeOptionId::new());

        let response = ProductAttributeValueResponse::enriched(&value, Some(&details));

        assert!(response.attribute.is_some());
        assert!(response.option.is_none());
        assert_eq!(response.option_id, Some(stored_option_id.value()));
    }

    #[test]
    fn missing_details_fall_back_to_ids_only() {
        let attribute_id = AttributeId::new();
        let value =
            ProductAttributeValue::reconstitute(attribute_id, None, Some("42".to_owned()))
                .unwrap();

        let response = ProductAttributeValueResponse::enriched(&value, None);

        assert!(response.attribute.is_none());
        assert!(response.option.is_none());
        assert_eq!(response.value.as_deref(), Some("42"));
    }
}

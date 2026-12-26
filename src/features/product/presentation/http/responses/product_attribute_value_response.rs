use serde::Serialize;
use uuid::Uuid;

use crate::features::product::application::ProductAttributeValueDetails;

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

impl From<&ProductAttributeValueDetails> for ProductAttributeValueResponse {
    fn from(details: &ProductAttributeValueDetails) -> Self {
        Self {
            attribute_id: details.attribute_id.value(),
            attribute: details
                .attribute
                .as_ref()
                .map(|attribute| ProductAttributeResponse {
                    code: attribute.code.clone(),
                    title_fa: attribute.title_fa.clone(),
                    title_en: attribute.title_en.clone(),
                    data_type: attribute.data_type.clone(),
                    unit: attribute.unit.clone(),
                }),
            option_id: details.option_id.map(|option_id| option_id.value()),
            option: details
                .option
                .as_ref()
                .map(|option| ProductAttributeOptionResponse {
                    code: option.code.clone(),
                    title_fa: option.title_fa.clone(),
                    title_en: option.title_en.clone(),
                }),
            value: details.value.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        features::product::application::ports::{
            AttributeCatalogDetails, AttributeCatalogOptionDetails,
        },
        shared::kernel::{AttributeId, AttributeOptionId},
    };

    fn color_details() -> AttributeCatalogDetails {
        AttributeCatalogDetails {
            code: "color".to_owned(),
            title_fa: "رنگ".to_owned(),
            title_en: "Color".to_owned(),
            data_type: "select".to_owned(),
            unit: None,
            options: Vec::new(),
        }
    }

    #[test]
    fn maps_option_value_with_attribute_and_option_details() {
        let attribute_id = AttributeId::new();
        let option_id = AttributeOptionId::new();
        let details = ProductAttributeValueDetails {
            attribute_id,
            attribute: Some(color_details()),
            option_id: Some(option_id),
            option: Some(AttributeCatalogOptionDetails {
                id: option_id,
                code: "red".to_owned(),
                title_fa: "قرمز".to_owned(),
                title_en: "Red".to_owned(),
            }),
            value: None,
        };

        let response = ProductAttributeValueResponse::from(&details);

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
    fn maps_free_value_without_option_details() {
        let details = ProductAttributeValueDetails {
            attribute_id: AttributeId::new(),
            attribute: Some(AttributeCatalogDetails {
                code: "warranty".to_owned(),
                title_fa: "گارانتی".to_owned(),
                title_en: "Warranty".to_owned(),
                data_type: "text".to_owned(),
                unit: None,
                options: Vec::new(),
            }),
            option_id: None,
            option: None,
            value: Some("18 months".to_owned()),
        };

        let response = ProductAttributeValueResponse::from(&details);

        assert!(response.option.is_none());
        assert_eq!(response.value.as_deref(), Some("18 months"));
        assert_eq!(
            response.attribute.expect("attribute details present").code,
            "warranty"
        );
    }

    #[test]
    fn maps_missing_attribute_details_to_none() {
        let details = ProductAttributeValueDetails {
            attribute_id: AttributeId::new(),
            attribute: None,
            option_id: None,
            option: None,
            value: Some("42".to_owned()),
        };

        let response = ProductAttributeValueResponse::from(&details);

        assert!(response.attribute.is_none());
        assert!(response.option.is_none());
        assert_eq!(response.value.as_deref(), Some("42"));
    }
}

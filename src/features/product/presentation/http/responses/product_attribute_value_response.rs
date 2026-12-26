use serde::Serialize;

use crate::features::product::application::{
    ProductAttributeDetails, ProductAttributeOptionDetails, ProductAttributeValueDetails,
};

/// The attribute one of a product's values belongs to, with the
/// product's own values for it: selected options and/or free-form
/// values.
///
/// Attributes are presented id-less; attribute display data lives
/// only here, never as bare ids next to raw values.
#[derive(Debug, Serialize)]
pub struct ProductAttributeResponse {
    pub code: String,
    pub title_fa: String,
    pub title_en: String,
    pub data_type: String,
    pub unit: Option<String>,
    pub values: Vec<ProductAttributeValueResponse>,
}

impl From<&ProductAttributeDetails> for ProductAttributeResponse {
    fn from(details: &ProductAttributeDetails) -> Self {
        Self {
            code: details.code.clone(),
            title_fa: details.title_fa.clone(),
            title_en: details.title_en.clone(),
            data_type: details.data_type.clone(),
            unit: details.unit.clone(),
            values: details
                .values
                .iter()
                .map(ProductAttributeValueResponse::from)
                .collect(),
        }
    }
}

/// The option a product value selects, with its display data.
#[derive(Debug, Serialize)]
pub struct ProductAttributeOptionResponse {
    pub code: String,
    pub title_fa: String,
    pub title_en: String,
}

impl From<&ProductAttributeOptionDetails> for ProductAttributeOptionResponse {
    fn from(details: &ProductAttributeOptionDetails) -> Self {
        Self {
            code: details.code.clone(),
            title_fa: details.title_fa.clone(),
            title_en: details.title_en.clone(),
        }
    }
}

/// One resolved value of an attribute on a product, serialized
/// untagged: an option selected by the stored value appears as the
/// option object, a free-form product attribute value as the raw
/// stored text.
#[derive(Debug, Serialize)]
#[serde(untagged)]
pub enum ProductAttributeValueResponse {
    Option(ProductAttributeOptionResponse),
    Value(String),
}

impl From<&ProductAttributeValueDetails> for ProductAttributeValueResponse {
    fn from(details: &ProductAttributeValueDetails) -> Self {
        match details {
            ProductAttributeValueDetails::Option(option) => {
                Self::Option(ProductAttributeOptionResponse::from(option))
            }
            ProductAttributeValueDetails::Value(value) => Self::Value(value.clone()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn red_option() -> ProductAttributeOptionDetails {
        ProductAttributeOptionDetails {
            code: "red".to_owned(),
            title_fa: "قرمز".to_owned(),
            title_en: "Red".to_owned(),
        }
    }

    #[test]
    fn maps_attribute_with_option_value() {
        let details = ProductAttributeDetails {
            code: "color".to_owned(),
            title_fa: "رنگ".to_owned(),
            title_en: "Color".to_owned(),
            data_type: "select".to_owned(),
            unit: None,
            values: vec![ProductAttributeValueDetails::Option(red_option())],
        };

        let response = ProductAttributeResponse::from(&details);

        assert_eq!(response.code, "color");
        assert_eq!(response.title_en, "Color");
        assert_eq!(response.data_type, "select");
        assert!(response.unit.is_none());
        assert_eq!(response.values.len(), 1);

        let ProductAttributeValueResponse::Option(option) = &response.values[0] else {
            panic!("expected the value to be serialized as an option");
        };
        assert_eq!(option.code, "red");
        assert_eq!(option.title_en, "Red");
    }

    #[test]
    fn maps_attribute_with_free_value() {
        let details = ProductAttributeDetails {
            code: "warranty".to_owned(),
            title_fa: "گارانتی".to_owned(),
            title_en: "Warranty".to_owned(),
            data_type: "text".to_owned(),
            unit: None,
            values: vec![ProductAttributeValueDetails::Value("18 months".to_owned())],
        };

        let response = ProductAttributeResponse::from(&details);
        assert_eq!(response.values.len(), 1);

        let ProductAttributeValueResponse::Value(value) = &response.values[0] else {
            panic!("expected the value to be serialized as a free-form value");
        };
        assert_eq!(value, "18 months");
    }

    #[test]
    fn serializes_option_values_as_objects_and_free_values_as_strings() {
        let attribute = ProductAttributeResponse::from(&ProductAttributeDetails {
            code: "color".to_owned(),
            title_fa: "رنگ".to_owned(),
            title_en: "Color".to_owned(),
            data_type: "select".to_owned(),
            unit: None,
            values: vec![
                ProductAttributeValueDetails::Option(red_option()),
                ProductAttributeValueDetails::Value("42".to_owned()),
            ],
        });

        let json = serde_json::to_value(&attribute).expect("response serializes");

        assert_eq!(json["code"], "color");
        assert_eq!(json["values"][0]["code"], "red");
        assert_eq!(json["values"][0]["title_en"], "Red");
        assert!(json["values"][0].get("id").is_none());
        assert_eq!(json["values"][1], "42");
    }
}

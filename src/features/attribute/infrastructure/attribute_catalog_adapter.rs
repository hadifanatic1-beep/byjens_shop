use std::sync::Arc;

use async_trait::async_trait;

use crate::features::{
    attribute::{
        application::ports::AttributeRepository,
        domain::{AttributeDataType, AttributeId, AttributeStatus},
    },
    product::application::ports::{
        AttributeCatalog, AttributeCatalogError, AttributeOptionSnapshot, AttributeSnapshot,
        AttributeValueKind,
    },
};

/// Implements the product-defined `AttributeCatalog` port on the
/// attribute side.
///
/// The attribute feature answers product's query here: it loads the
/// `Attribute` aggregate through its own repository and translates it
/// into the snapshot product defined. Product therefore never sees the
/// attribute domain model or its repository port.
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
    async fn find_attribute(
        &self,
        attribute_id: AttributeId,
    ) -> Result<Option<AttributeSnapshot>, AttributeCatalogError> {
        let attribute = self
            .attribute_repository
            .find_by_id(attribute_id)
            .await
            .map_err(|error| AttributeCatalogError::Storage(Box::new(error)))?;

        let Some(attribute) = attribute else {
            return Ok(None);
        };

        let kind = match attribute.data_type() {
            AttributeDataType::Text => AttributeValueKind::Text,
            AttributeDataType::Number => AttributeValueKind::Number,
            AttributeDataType::Boolean => AttributeValueKind::Boolean,
            AttributeDataType::Select | AttributeDataType::MultiSelect => {
                AttributeValueKind::Options
            }
        };

        Ok(Some(AttributeSnapshot {
            is_active: attribute.status() == AttributeStatus::Active,
            kind,
            options: attribute
                .options()
                .iter()
                .map(|option| AttributeOptionSnapshot {
                    option_id: option.id(),
                    is_active: option.is_active(),
                })
                .collect(),
        }))
    }
}

use async_trait::async_trait;
use mockall::automock;
use thiserror::Error;

use crate::features::attribute::domain::{AttributeId, AttributeOptionId};

#[derive(Debug, Error)]
pub enum AttributeCatalogError {
    #[error("Failed to load attribute")]
    Storage(#[source] Box<dyn std::error::Error + Send + Sync>),
}

/// The kinds of attribute values product validation distinguishes.
/// Select-like attributes collapse into `Options`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttributeValueKind {
    Text,
    Number,
    Boolean,
    Options,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttributeOptionSnapshot {
    pub option_id: AttributeOptionId,
    pub is_active: bool,
}

/// The facts about an attribute that product needs to validate a value.
///
/// Product defines this port and depends only on this snapshot — never on
/// the attribute aggregate or on the attribute feature's repository port.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttributeSnapshot {
    pub is_active: bool,
    pub kind: AttributeValueKind,
    pub options: Vec<AttributeOptionSnapshot>,
}

#[automock]
#[async_trait]
pub trait AttributeCatalog: Send + Sync {
    async fn find_attribute(
        &self,
        attribute_id: AttributeId,
    ) -> Result<Option<AttributeSnapshot>, AttributeCatalogError>;
}

use std::sync::Arc;

use chrono::Utc;

use crate::features::attribute::{
    application::ports::{AttributeRepository, AttributeRepositoryError},
    domain::{AttributeError, AttributeId},
};

#[derive(Debug, thiserror::Error)]
pub enum ActivateAttributeError {
    #[error("Attribute was not found")]
    AttributeNotFound,

    #[error(transparent)]
    Domain(#[from] AttributeError),

    #[error(transparent)]
    Repository(#[from] AttributeRepositoryError),
}

#[derive(Debug)]
pub struct ActivateAttributeCommand {
    pub attribute_id: AttributeId,
}

pub struct ActivateAttribute {
    repository: Arc<dyn AttributeRepository>,
}

impl ActivateAttribute {
    pub fn new(repository: Arc<dyn AttributeRepository>) -> Self {
        Self { repository }
    }

    pub async fn execute(
        &self,
        command: ActivateAttributeCommand,
    ) -> Result<(), ActivateAttributeError> {
        let mut attribute = self
            .repository
            .find_by_id(command.attribute_id)
            .await?
            .ok_or(ActivateAttributeError::AttributeNotFound)?;

        let expected_updated_at = attribute.updated_at();
        attribute.activate(Utc::now())?;

        self.repository
            .update(attribute, expected_updated_at)
            .await?;

        Ok(())
    }
}

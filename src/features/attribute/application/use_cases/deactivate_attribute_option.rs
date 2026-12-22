use std::sync::Arc;

use crate::features::attribute::domain::{AttributeId, AttributeOptionId};
use chrono::Utc;
use thiserror::Error;

use crate::features::attribute::application::ports::{
    AttributeRepository, AttributeRepositoryError,
};
use crate::features::attribute::domain::AttributeError;

pub struct DeactivateAttributeOptionCommand {
    pub attribute_id: AttributeId,
    pub option_id: AttributeOptionId,
}

#[derive(Debug, Error)]
pub enum DeactivateAttributeOptionError {
    #[error("Attribute was not found")]
    AttributeNotFound,

    #[error(transparent)]
    Domain(#[from] AttributeError),

    #[error(transparent)]
    Repository(#[from] AttributeRepositoryError),
}

pub struct DeactivateAttributeOption {
    repository: Arc<dyn AttributeRepository>,
}

impl DeactivateAttributeOption {
    pub fn new(repository: Arc<dyn AttributeRepository>) -> Self {
        Self { repository }
    }

    pub async fn execute(
        &self,
        command: DeactivateAttributeOptionCommand,
    ) -> Result<(), DeactivateAttributeOptionError> {
        let mut attribute = self
            .repository
            .find_by_id(command.attribute_id)
            .await?
            .ok_or(DeactivateAttributeOptionError::AttributeNotFound)?;

        let expected_updated_at = attribute.updated_at();
        attribute.deactivate_option(command.option_id, Utc::now())?;

        self.repository
            .update(attribute, expected_updated_at)
            .await?;

        Ok(())
    }
}

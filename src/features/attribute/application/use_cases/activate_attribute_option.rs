use thiserror::Error;

use crate::features::attribute::domain::AttributeError;
use crate::features::attribute::domain::{AttributeId, AttributeOptionId};
use std::sync::Arc;

use chrono::Utc;

use crate::features::attribute::application::ports::{
    AttributeRepository, AttributeRepositoryError,
};

pub struct ActivateAttributeOptionCommand {
    pub attribute_id: AttributeId,
    pub option_id: AttributeOptionId,
}

#[derive(Debug, Error)]
pub enum ActivateAttributeOptionError {
    #[error("Attribute was not found")]
    AttributeNotFound,

    #[error(transparent)]
    Domain(#[from] AttributeError),

    #[error(transparent)]
    Repository(#[from] AttributeRepositoryError),
}

pub struct ActivateAttributeOption {
    repository: Arc<dyn AttributeRepository>,
}

impl ActivateAttributeOption {
    pub fn new(repository: Arc<dyn AttributeRepository>) -> Self {
        Self { repository }
    }

    pub async fn execute(
        &self,
        command: ActivateAttributeOptionCommand,
    ) -> Result<(), ActivateAttributeOptionError> {
        let mut attribute = self
            .repository
            .find_by_id(command.attribute_id)
            .await?
            .ok_or(ActivateAttributeOptionError::AttributeNotFound)?;

        let expected_updated_at = attribute.updated_at();
        attribute.activate_option(command.option_id, Utc::now())?;

        self.repository
            .update(attribute, expected_updated_at)
            .await?;

        Ok(())
    }
}

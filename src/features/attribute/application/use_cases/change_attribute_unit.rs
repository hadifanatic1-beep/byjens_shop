use chrono::Utc;
use std::sync::Arc;

use crate::features::attribute::{
    application::ports::{AttributeRepository, AttributeRepositoryError},
    domain::{AttributeError, AttributeId, AttributeUnit},
};

pub struct ChangeAttributeUnitCommand {
    pub id: AttributeId,
    pub unit: Option<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum ChangeAttributeUnitError {
    #[error("Attribute was not found")]
    NotFound,

    #[error(transparent)]
    Domain(#[from] AttributeError),

    #[error(transparent)]
    Repository(#[from] AttributeRepositoryError),
}

pub struct ChangeAttributeUnit {
    repository: Arc<dyn AttributeRepository>,
}

impl ChangeAttributeUnit {
    pub fn new(repository: Arc<dyn AttributeRepository>) -> Self {
        Self { repository }
    }

    pub async fn execute(
        &self,
        command: ChangeAttributeUnitCommand,
    ) -> Result<(), ChangeAttributeUnitError> {
        let mut attribute = self
            .repository
            .find_by_id(command.id)
            .await?
            .ok_or(ChangeAttributeUnitError::NotFound)?;

        let unit = command
            .unit
            .map(AttributeUnit::new)
            .transpose()
            .map_err(AttributeError::from)?;

        let expected_updated_at = attribute.updated_at();
        attribute.change_unit(unit, Utc::now())?;

        self.repository
            .update(attribute, expected_updated_at)
            .await?;

        Ok(())
    }
}

use std::sync::Arc;

use chrono::Utc;

use crate::features::attribute::{
    application::ports::{AttributeRepository, AttributeRepositoryError},
    domain::{AttributeError, AttributeId},
};

pub struct ArchiveAttribute {
    repository: Arc<dyn AttributeRepository>,
}

pub struct ArchiveAttributeCommand {
    pub attribute_id: AttributeId,
}

#[derive(Debug, thiserror::Error)]
pub enum ArchiveAttributeError {
    #[error("Attribute was not found")]
    AttributeNotFound,

    #[error(transparent)]
    Domain(#[from] AttributeError),

    #[error(transparent)]
    Repository(#[from] AttributeRepositoryError),
}

impl ArchiveAttribute {
    pub fn new(repository: Arc<dyn AttributeRepository>) -> Self {
        Self { repository }
    }

    pub async fn execute(
        &self,
        command: ArchiveAttributeCommand,
    ) -> Result<(), ArchiveAttributeError> {
        let mut attribute = self
            .repository
            .find_by_id(command.attribute_id)
            .await?
            .ok_or(ArchiveAttributeError::AttributeNotFound)?;

        let expected_updated_at = attribute.updated_at();
        attribute.archive(Utc::now())?;

        self.repository
            .update(attribute, expected_updated_at)
            .await?;

        Ok(())
    }
}

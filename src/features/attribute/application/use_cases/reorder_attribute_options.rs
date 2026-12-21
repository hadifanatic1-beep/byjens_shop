use std::sync::Arc;

use chrono::Utc;

use crate::features::attribute::{
    application::ports::{AttributeRepository, AttributeRepositoryError},
    domain::value_objects::{AttributeId, AttributeOptionId},
};

#[derive(Debug, thiserror::Error)]
pub enum ReorderAttributeOptionsError {
    #[error("Attribute was not found")]
    AttributeNotFound,

    #[error(transparent)]
    Repository(AttributeRepositoryError),
}

impl From<AttributeRepositoryError> for ReorderAttributeOptionsError {
    fn from(error: AttributeRepositoryError) -> Self {
        match error {
            AttributeRepositoryError::NotFound => Self::AttributeNotFound,
            other => Self::Repository(other),
        }
    }
}

#[derive(Debug)]
pub struct ReorderAttributeOptionsCommand {
    pub attribute_id: AttributeId,
    pub option_id: AttributeOptionId,
    pub new_position: i32,
}

pub struct ReorderAttributeOptions {
    repository: Arc<dyn AttributeRepository>,
}

impl ReorderAttributeOptions {
    pub fn new(repository: Arc<dyn AttributeRepository>) -> Self {
        Self { repository }
    }

    pub async fn execute(
        &self,
        command: ReorderAttributeOptionsCommand,
    ) -> Result<(), ReorderAttributeOptionsError> {
        self.repository
            .reorder_options(
                command.attribute_id,
                command.option_id,
                command.new_position,
                Utc::now(),
            )
            .await?;

        Ok(())
    }
}

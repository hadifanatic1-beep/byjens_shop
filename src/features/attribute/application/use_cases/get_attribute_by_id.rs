use std::sync::Arc;

use crate::features::attribute::{
    application::ports::{AttributeRepository, AttributeRepositoryError},
    domain::{Attribute, AttributeId},
};

pub struct GetAttributeById {
    repository: Arc<dyn AttributeRepository>,
}

#[derive(Debug, thiserror::Error)]
pub enum GetAttributeByIdError {
    #[error(transparent)]
    Repository(#[from] AttributeRepositoryError),
}

impl GetAttributeById {
    pub fn new(repository: Arc<dyn AttributeRepository>) -> Self {
        Self { repository }
    }

    pub async fn execute(
        &self,
        id: AttributeId,
    ) -> Result<Option<Attribute>, GetAttributeByIdError> {
        Ok(self.repository.find_by_id(id).await?)
    }
}

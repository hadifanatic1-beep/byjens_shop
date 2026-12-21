use std::sync::Arc;

use thiserror::Error;

use crate::features::attribute::{
    application::ports::{AttributeRepository, AttributeRepositoryError},
    domain::{Attribute, AttributeCode},
};

#[derive(Debug, Error)]
pub enum GetAttributeByCodeError {
    #[error("Attribute was not found")]
    NotFound,

    #[error(transparent)]
    Repository(#[from] AttributeRepositoryError),
}

pub struct GetAttributeByCode {
    repository: Arc<dyn AttributeRepository>,
}

impl GetAttributeByCode {
    pub fn new(repository: Arc<dyn AttributeRepository>) -> Self {
        Self { repository }
    }

    pub async fn execute(&self, code: AttributeCode) -> Result<Attribute, GetAttributeByCodeError> {
        self.repository
            .find_by_code(&code)
            .await?
            .ok_or(GetAttributeByCodeError::NotFound)
    }
}

use std::sync::Arc;

use chrono::Utc;

use crate::features::product_type::{
    application::ports::{ProductTypeRepository, ProductTypeRepositoryError},
    domain::{ProductTypeError, ProductTypeId},
};

#[derive(Debug, thiserror::Error)]
pub enum ActivateProductTypeError {
    #[error("Product type was not found")]
    ProductTypeNotFound,

    #[error(transparent)]
    Domain(#[from] ProductTypeError),

    #[error(transparent)]
    Repository(#[from] ProductTypeRepositoryError),
}

#[derive(Debug)]
pub struct ActivateProductTypeCommand {
    pub product_type_id: ProductTypeId,
}

pub struct ActivateProductType {
    repository: Arc<dyn ProductTypeRepository>,
}

impl ActivateProductType {
    pub fn new(repository: Arc<dyn ProductTypeRepository>) -> Self {
        Self { repository }
    }

    pub async fn execute(
        &self,
        command: ActivateProductTypeCommand,
    ) -> Result<(), ActivateProductTypeError> {
        let mut product_type = self
            .repository
            .find_by_id(command.product_type_id)
            .await?
            .ok_or(ActivateProductTypeError::ProductTypeNotFound)?;

        let expected_updated_at = product_type.updated_at();
        product_type.activate(Utc::now())?;

        self.repository
            .update(product_type, expected_updated_at)
            .await?;

        Ok(())
    }
}

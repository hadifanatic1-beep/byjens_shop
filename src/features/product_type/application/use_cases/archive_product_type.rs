use std::sync::Arc;

use chrono::Utc;

use crate::features::product_type::{
    application::ports::{ProductTypeRepository, ProductTypeRepositoryError},
    domain::{ProductTypeError, ProductTypeId},
};

pub struct ArchiveProductType {
    repository: Arc<dyn ProductTypeRepository>,
}

pub struct ArchiveProductTypeCommand {
    pub product_type_id: ProductTypeId,
}

#[derive(Debug, thiserror::Error)]
pub enum ArchiveProductTypeError {
    #[error("Product type was not found")]
    ProductTypeNotFound,

    #[error(transparent)]
    Domain(#[from] ProductTypeError),

    #[error(transparent)]
    Repository(#[from] ProductTypeRepositoryError),
}

impl ArchiveProductType {
    pub fn new(repository: Arc<dyn ProductTypeRepository>) -> Self {
        Self { repository }
    }

    pub async fn execute(
        &self,
        command: ArchiveProductTypeCommand,
    ) -> Result<(), ArchiveProductTypeError> {
        let mut product_type = self
            .repository
            .find_by_id(command.product_type_id)
            .await?
            .ok_or(ArchiveProductTypeError::ProductTypeNotFound)?;

        let expected_updated_at = product_type.updated_at();
        product_type.archive(Utc::now())?;

        self.repository
            .update(product_type, expected_updated_at)
            .await?;

        Ok(())
    }
}

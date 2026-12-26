use std::sync::Arc;

use chrono::Utc;

use crate::{
    features::product_type::{
        application::ports::{ProductTypeRepository, ProductTypeRepositoryError},
        domain::{ProductTypeError, ProductTypeId, ProductTypeTitleEn, ProductTypeTitleFa},
    },
    shared::patch::FieldPatch,
};

pub struct UpdateProductTypeDetailsCommand {
    pub id: ProductTypeId,
    pub title_fa: Option<String>,
    pub title_en: Option<String>,
    pub description: FieldPatch<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum UpdateProductTypeDetailsError {
    #[error("Product type was not found")]
    NotFound,

    #[error(transparent)]
    Domain(#[from] ProductTypeError),

    #[error(transparent)]
    Repository(#[from] ProductTypeRepositoryError),
}

pub struct UpdateProductTypeDetails {
    repository: Arc<dyn ProductTypeRepository>,
}

impl UpdateProductTypeDetails {
    pub fn new(repository: Arc<dyn ProductTypeRepository>) -> Self {
        Self { repository }
    }

    pub async fn execute(
        &self,
        command: UpdateProductTypeDetailsCommand,
    ) -> Result<(), UpdateProductTypeDetailsError> {
        let mut product_type = self
            .repository
            .find_by_id(command.id)
            .await?
            .ok_or(UpdateProductTypeDetailsError::NotFound)?;

        let title_fa = command
            .title_fa
            .map(ProductTypeTitleFa::new)
            .transpose()
            .map_err(ProductTypeError::from)?;
        let title_en = command
            .title_en
            .map(ProductTypeTitleEn::new)
            .transpose()
            .map_err(ProductTypeError::from)?;

        let expected_updated_at = product_type.updated_at();
        let now = Utc::now();

        product_type.update_details(title_fa, title_en, command.description.into_change(), now)?;

        self.repository
            .update(product_type, expected_updated_at)
            .await?;

        Ok(())
    }
}

use std::sync::Arc;

use chrono::Utc;
use thiserror::Error;

use crate::features::product_type::{
    application::ports::{ProductTypeRepository, ProductTypeRepositoryError},
    domain::{
        ProductType, ProductTypeCode, ProductTypeError, ProductTypeId, ProductTypeTitleEn,
        ProductTypeTitleFa,
    },
};

pub struct CreateProductTypeCommand {
    pub code: String,
    pub title_fa: String,
    pub title_en: String,
    pub description: Option<String>,
}

#[derive(Debug, Error)]
pub enum CreateProductTypeError {
    #[error(transparent)]
    Domain(#[from] ProductTypeError),

    #[error(transparent)]
    Repository(#[from] ProductTypeRepositoryError),
}

pub struct CreateProductType {
    repository: Arc<dyn ProductTypeRepository>,
}

impl CreateProductType {
    pub fn new(repository: Arc<dyn ProductTypeRepository>) -> Self {
        Self { repository }
    }

    pub async fn execute(
        &self,
        command: CreateProductTypeCommand,
    ) -> Result<ProductTypeId, CreateProductTypeError> {
        let code = ProductTypeCode::new(command.code).map_err(ProductTypeError::from)?;
        let title_fa =
            ProductTypeTitleFa::new(command.title_fa).map_err(ProductTypeError::from)?;
        let title_en =
            ProductTypeTitleEn::new(command.title_en).map_err(ProductTypeError::from)?;

        let product_type = ProductType::create(
            ProductTypeId::new(),
            code,
            title_fa,
            title_en,
            command.description,
            Utc::now(),
        )?;

        let id = product_type.id();

        self.repository.insert(product_type).await?;

        Ok(id)
    }
}

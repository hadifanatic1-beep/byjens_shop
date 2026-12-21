use std::sync::Arc;

use thiserror::Error;

use crate::{
    features::product::{
        application::ports::{ProductRepository, ProductRepositoryError},
        domain::{Product, ProductError, ProductId},
    },
    shared::http::request::fields::NullableField,
};

pub struct UpdateProductDetails {
    repository: Arc<dyn ProductRepository>,
}

impl UpdateProductDetails {
    pub fn new(repository: Arc<dyn ProductRepository>) -> Self {
        Self { repository }
    }

    pub async fn execute(
        &self,
        command: UpdateProductDetailsCommand,
    ) -> Result<Product, UpdateProductDetailsError> {
        let mut product = self
            .repository
            .find_by_id(command.id)
            .await
            .map_err(UpdateProductDetailsError::Unexpected)?
            .ok_or(UpdateProductDetailsError::ProductNotFound)?;

        if let Some(title_fa) = command.title_fa {
            product.change_title_fa(title_fa)?;
        }

        if let Some(title_en) = command.title_en {
            product.change_title_en(title_en)?;
        }

        if let Some(slug) = command.slug {
            product.change_slug(slug)?;
        }

        match command.description {
            NullableField::Missing => {}
            NullableField::Null => product.change_description(None),
            NullableField::Value(description) => product.change_description(Some(description)),
        }

        self.repository
            .update(product)
            .await
            .map_err(|error| match error {
                ProductRepositoryError::NotFound => UpdateProductDetailsError::ProductNotFound,
                ProductRepositoryError::DuplicateSlug => UpdateProductDetailsError::DuplicateSlug,
                other => UpdateProductDetailsError::Unexpected(other),
            })
    }
}

pub struct UpdateProductDetailsCommand {
    pub id: ProductId,
    pub title_fa: Option<String>,
    pub title_en: Option<String>,
    pub slug: Option<String>,
    pub description: NullableField<String>,
}

#[derive(Debug, Error)]
pub enum UpdateProductDetailsError {
    #[error("Product not found")]
    ProductNotFound,

    #[error("Product slug already exists")]
    DuplicateSlug,

    #[error(transparent)]
    Domain(#[from] ProductError),

    #[error("Unexpected error during product update")]
    Unexpected(#[source] ProductRepositoryError),
}

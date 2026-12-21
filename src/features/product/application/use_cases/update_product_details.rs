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
            NullableField::Null => product.change_description(None)?,
            NullableField::Value(description) => product.change_description(Some(description))?,
        }

        self.repository
            .update(product)
            .await
            .map_err(|error| match error {
                ProductRepositoryError::NotFound => UpdateProductDetailsError::ProductNotFound,
                ProductRepositoryError::DuplicateSlug => UpdateProductDetailsError::DuplicateSlug,
                ProductRepositoryError::Conflict => {
                    UpdateProductDetailsError::ConcurrentModification
                }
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

    #[error("Product was modified concurrently")]
    ConcurrentModification,

    #[error(transparent)]
    Domain(#[from] ProductError),

    #[error("Unexpected error during product update")]
    Unexpected(#[source] ProductRepositoryError),
}

#[cfg(test)]
mod tests {
    use chrono::Utc;
    use mockall::predicate::eq;

    use super::*;
    use crate::features::product::application::{
        MockProductRepository, ports::ProductRepositoryError,
    };

    fn product() -> Product {
        Product::create(
            ProductId::new(),
            "گوشی هوشمند",
            "Smartphone",
            "smartphone",
            Some("A smartphone".to_owned()),
            Utc::now(),
        )
        .unwrap()
    }

    fn command(id: ProductId) -> UpdateProductDetailsCommand {
        UpdateProductDetailsCommand {
            id,
            title_fa: None,
            title_en: None,
            slug: None,
            description: NullableField::Missing,
        }
    }

    #[tokio::test]
    async fn should_clear_description_when_null_is_provided() {
        let product = product();
        let product_id = product.id();

        let mut repository = MockProductRepository::new();

        repository
            .expect_find_by_id()
            .with(eq(product_id))
            .times(1)
            .returning(move |_| Ok(Some(product.clone())));

        repository.expect_update().times(1).returning(|product| {
            assert_eq!(product.description(), None);
            Ok(product)
        });

        let use_case = UpdateProductDetails::new(Arc::new(repository));

        let mut command = command(product_id);
        command.description = NullableField::Null;

        let result = use_case.execute(command).await;

        let updated = result.expect("Product details should be updated");
        assert_eq!(updated.description(), None);
    }

    #[tokio::test]
    async fn should_keep_description_when_missing_is_provided() {
        let product = product();
        let product_id = product.id();

        let mut repository = MockProductRepository::new();

        repository
            .expect_find_by_id()
            .times(1)
            .returning(move |_| Ok(Some(product.clone())));

        repository.expect_update().times(1).returning(|product| {
            assert_eq!(product.description(), Some("A smartphone"));
            Ok(product)
        });

        let use_case = UpdateProductDetails::new(Arc::new(repository));

        let result = use_case.execute(command(product_id)).await;

        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn should_return_product_not_found_when_product_does_not_exist() {
        let mut repository = MockProductRepository::new();

        repository
            .expect_find_by_id()
            .times(1)
            .returning(|_| Ok(None));

        let use_case = UpdateProductDetails::new(Arc::new(repository));

        let result = use_case.execute(command(ProductId::new())).await;

        assert!(matches!(
            result,
            Err(UpdateProductDetailsError::ProductNotFound)
        ));
    }

    #[tokio::test]
    async fn should_return_concurrent_modification_when_product_was_modified() {
        let product = product();
        let product_id = product.id();

        let mut repository = MockProductRepository::new();

        repository
            .expect_find_by_id()
            .with(eq(product_id))
            .times(1)
            .returning(move |_| Ok(Some(product.clone())));

        repository
            .expect_update()
            .times(1)
            .returning(|_| Err(ProductRepositoryError::Conflict));

        let use_case = UpdateProductDetails::new(Arc::new(repository));

        let result = use_case.execute(command(product_id)).await;

        assert!(matches!(
            result,
            Err(UpdateProductDetailsError::ConcurrentModification)
        ));
    }
}

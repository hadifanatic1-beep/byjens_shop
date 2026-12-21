use std::sync::Arc;

use thiserror::Error;

use crate::features::{
    attribute::domain::AttributeId,
    product::{
        application::ports::{ProductRepository, ProductRepositoryError},
        domain::{Product, ProductError, ProductId},
    },
};

pub struct RemoveProductAttributeValue {
    repository: Arc<dyn ProductRepository>,
}

impl RemoveProductAttributeValue {
    pub fn new(repository: Arc<dyn ProductRepository>) -> Self {
        Self { repository }
    }

    pub async fn execute(
        &self,
        command: RemoveProductAttributeValueCommand,
    ) -> Result<Product, RemoveProductAttributeValueError> {
        let mut product = self
            .repository
            .find_by_id(command.product_id)
            .await
            .map_err(RemoveProductAttributeValueError::Unexpected)?
            .ok_or(RemoveProductAttributeValueError::ProductNotFound)?;

        product
            .remove_attribute_value(command.attribute_id)
            .map_err(|error| match error {
                ProductError::AttributeValueNotFound => {
                    RemoveProductAttributeValueError::AttributeValueNotFound
                }
                other => RemoveProductAttributeValueError::Domain(other),
            })?;

        self.repository
            .update(product)
            .await
            .map_err(|error| match error {
                ProductRepositoryError::NotFound => {
                    RemoveProductAttributeValueError::ProductNotFound
                }
                ProductRepositoryError::Conflict => {
                    RemoveProductAttributeValueError::ConcurrentModification
                }
                other => RemoveProductAttributeValueError::Unexpected(other),
            })
    }
}

pub struct RemoveProductAttributeValueCommand {
    pub product_id: ProductId,
    pub attribute_id: AttributeId,
}

#[derive(Debug, Error)]
pub enum RemoveProductAttributeValueError {
    #[error("Product not found")]
    ProductNotFound,

    #[error("Attribute value not found for this product")]
    AttributeValueNotFound,

    #[error("Product was modified concurrently")]
    ConcurrentModification,

    #[error(transparent)]
    Domain(#[from] ProductError),

    #[error("Unexpected error while removing product attribute value")]
    Unexpected(#[source] ProductRepositoryError),
}

#[cfg(test)]
mod tests {
    use chrono::Utc;
    use mockall::predicate::eq;

    use super::*;
    use crate::features::product::{
        application::{MockProductRepository, ports::ProductRepositoryError},
        domain::ProductAttributeValue,
    };

    fn product_with_value(attribute_id: AttributeId) -> Product {
        let mut product = Product::create(
            ProductId::new(),
            "گوشی هوشمند",
            "Smartphone",
            "smartphone",
            None,
            Utc::now(),
        )
        .unwrap();

        product
            .add_attribute_value(
                ProductAttributeValue::with_value(attribute_id, "18 months warranty").unwrap(),
            )
            .unwrap();

        product
    }

    #[tokio::test]
    async fn should_remove_existing_attribute_value() {
        let attribute_id = AttributeId::new();
        let product = product_with_value(attribute_id);
        let product_id = product.id();

        let mut repository = MockProductRepository::new();

        repository
            .expect_find_by_id()
            .with(eq(product_id))
            .times(1)
            .returning(move |_| Ok(Some(product.clone())));

        repository.expect_update().times(1).returning(|product| {
            assert!(product.attribute_values().is_empty());
            Ok(product)
        });

        let use_case = RemoveProductAttributeValue::new(Arc::new(repository));

        let result = use_case
            .execute(RemoveProductAttributeValueCommand {
                product_id,
                attribute_id,
            })
            .await;

        let product = result.expect("Attribute value should be removed");
        assert!(product.attribute_values().is_empty());
    }

    #[tokio::test]
    async fn should_return_product_not_found_when_product_does_not_exist() {
        let mut repository = MockProductRepository::new();

        repository
            .expect_find_by_id()
            .times(1)
            .returning(|_| Ok(None));

        let use_case = RemoveProductAttributeValue::new(Arc::new(repository));

        let result = use_case
            .execute(RemoveProductAttributeValueCommand {
                product_id: ProductId::new(),
                attribute_id: AttributeId::new(),
            })
            .await;

        assert!(matches!(
            result,
            Err(RemoveProductAttributeValueError::ProductNotFound)
        ));
    }

    #[tokio::test]
    async fn should_return_attribute_value_not_found_when_value_is_not_set() {
        let product = product_with_value(AttributeId::new());
        let product_id = product.id();

        let mut repository = MockProductRepository::new();

        repository
            .expect_find_by_id()
            .times(1)
            .returning(move |_| Ok(Some(product.clone())));

        let use_case = RemoveProductAttributeValue::new(Arc::new(repository));

        let result = use_case
            .execute(RemoveProductAttributeValueCommand {
                product_id,
                attribute_id: AttributeId::new(),
            })
            .await;

        assert!(matches!(
            result,
            Err(RemoveProductAttributeValueError::AttributeValueNotFound)
        ));
    }

    #[tokio::test]
    async fn should_return_concurrent_modification_when_product_was_modified() {
        let attribute_id = AttributeId::new();
        let product = product_with_value(attribute_id);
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

        let use_case = RemoveProductAttributeValue::new(Arc::new(repository));

        let result = use_case
            .execute(RemoveProductAttributeValueCommand {
                product_id,
                attribute_id,
            })
            .await;

        assert!(matches!(
            result,
            Err(RemoveProductAttributeValueError::ConcurrentModification)
        ));
    }
}

use std::sync::Arc;

use thiserror::Error;

use crate::{
    features::product::{
        application::{
            ProductDetails,
            ports::{
                AttributeCatalog, AttributeCatalogError, ProductRepository, ProductRepositoryError,
            },
        },
        domain::{ProductError, ProductId},
    },
    shared::kernel::AttributeId,
};

pub struct RemoveProductAttributeValue {
    repository: Arc<dyn ProductRepository>,
    attribute_catalog: Arc<dyn AttributeCatalog>,
}

impl RemoveProductAttributeValue {
    pub fn new(
        repository: Arc<dyn ProductRepository>,
        attribute_catalog: Arc<dyn AttributeCatalog>,
    ) -> Self {
        Self {
            repository,
            attribute_catalog,
        }
    }

    pub async fn execute(
        &self,
        command: RemoveProductAttributeValueCommand,
    ) -> Result<ProductDetails, RemoveProductAttributeValueError> {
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

        let updated = self
            .repository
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
            })?;

        ProductDetails::from_product(updated, self.attribute_catalog.as_ref())
            .await
            .map_err(RemoveProductAttributeValueError::AttributeDetailsUnavailable)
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

    #[error("Failed to load attribute details")]
    AttributeDetailsUnavailable(#[source] AttributeCatalogError),
}

#[cfg(test)]
mod tests {
    use chrono::Utc;
    use mockall::predicate::eq;

    use super::*;
    use crate::features::product::{
        application::{MockAttributeCatalog, MockProductRepository, ports::ProductRepositoryError},
        domain::{Product, ProductAttributeValue},
    };
    use crate::shared::kernel::ProductTypeId;

    fn product_with_value(attribute_id: AttributeId) -> Product {
        let mut product = Product::create(
            ProductId::new(),
            "گوشی هوشمند",
            "Smartphone",
            "smartphone",
            None,
            ProductTypeId::new(),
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

        let use_case = RemoveProductAttributeValue::new(
            Arc::new(repository),
            Arc::new(MockAttributeCatalog::new()),
        );

        let result = use_case
            .execute(RemoveProductAttributeValueCommand {
                product_id,
                attribute_id,
            })
            .await;

        let product = result.expect("Attribute value should be removed");
        assert!(product.attributes.is_empty());
    }

    #[tokio::test]
    async fn should_return_product_not_found_when_product_does_not_exist() {
        let mut repository = MockProductRepository::new();

        repository
            .expect_find_by_id()
            .times(1)
            .returning(|_| Ok(None));

        let use_case = RemoveProductAttributeValue::new(
            Arc::new(repository),
            Arc::new(MockAttributeCatalog::new()),
        );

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

        let use_case = RemoveProductAttributeValue::new(
            Arc::new(repository),
            Arc::new(MockAttributeCatalog::new()),
        );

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

        let use_case = RemoveProductAttributeValue::new(
            Arc::new(repository),
            Arc::new(MockAttributeCatalog::new()),
        );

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

use std::sync::Arc;

use thiserror::Error;

use crate::features::{
    attribute::domain::{AttributeId, AttributeOptionId},
    product::{
        application::{
            ports::{AttributeCatalog, ProductRepository, ProductRepositoryError},
            use_cases::attribute_value_validation::{
                ProductAttributeValueValidationError, build_product_attribute_value,
            },
        },
        domain::{Product, ProductId},
    },
};

pub struct SetProductAttributeValue {
    repository: Arc<dyn ProductRepository>,
    attribute_catalog: Arc<dyn AttributeCatalog>,
}

impl SetProductAttributeValue {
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
        command: SetProductAttributeValueCommand,
    ) -> Result<Product, SetProductAttributeValueError> {
        let mut product = self
            .repository
            .find_by_id(command.product_id)
            .await
            .map_err(SetProductAttributeValueError::Unexpected)?
            .ok_or(SetProductAttributeValueError::ProductNotFound)?;

        let value = build_product_attribute_value(
            self.attribute_catalog.as_ref(),
            command.attribute_id,
            command.option_id,
            command.value,
        )
        .await?;

        product.set_attribute_value(value);

        self.repository
            .update(product)
            .await
            .map_err(|error| match error {
                ProductRepositoryError::NotFound => SetProductAttributeValueError::ProductNotFound,
                ProductRepositoryError::Conflict => {
                    SetProductAttributeValueError::ConcurrentModification
                }
                other => SetProductAttributeValueError::Unexpected(other),
            })
    }
}

pub struct SetProductAttributeValueCommand {
    pub product_id: ProductId,
    pub attribute_id: AttributeId,
    pub option_id: Option<AttributeOptionId>,
    pub value: Option<String>,
}

#[derive(Debug, Error)]
pub enum SetProductAttributeValueError {
    #[error("Product not found")]
    ProductNotFound,

    #[error("Product was modified concurrently")]
    ConcurrentModification,

    #[error(transparent)]
    AttributeValue(#[from] ProductAttributeValueValidationError),

    #[error("Unexpected error while setting product attribute value")]
    Unexpected(#[source] ProductRepositoryError),
}

#[cfg(test)]
mod tests {
    use chrono::Utc;
    use mockall::predicate::eq;

    use super::*;
    use crate::features::{
        attribute::domain::{AttributeId, AttributeOptionId},
        product::{
            application::{
                MockAttributeCatalog, MockProductRepository,
                ports::{
                    AttributeOptionSnapshot, AttributeSnapshot, AttributeValueKind,
                    ProductRepositoryError,
                },
            },
            domain::ProductAttributeValue,
        },
    };

    fn product() -> Product {
        Product::create(
            ProductId::new(),
            "گوشی هوشمند",
            "Smartphone",
            "smartphone",
            None,
            Utc::now(),
        )
        .unwrap()
    }

    fn select_snapshot(options: Vec<(AttributeOptionId, bool)>) -> AttributeSnapshot {
        AttributeSnapshot {
            is_active: true,
            kind: AttributeValueKind::Options,
            options: options
                .into_iter()
                .map(|(option_id, is_active)| AttributeOptionSnapshot {
                    option_id,
                    is_active,
                })
                .collect(),
        }
    }

    #[tokio::test]
    async fn should_set_option_value_on_product() {
        let product = product();
        let product_id = product.id();

        let attribute_id = AttributeId::new();
        let option_id = AttributeOptionId::new();
        let attribute = select_snapshot(vec![(option_id, true)]);

        let mut repository = MockProductRepository::new();
        let mut attribute_catalog = MockAttributeCatalog::new();

        repository
            .expect_find_by_id()
            .with(eq(product_id))
            .times(1)
            .returning(move |_| Ok(Some(product.clone())));

        attribute_catalog
            .expect_find_attribute()
            .with(eq(attribute_id))
            .times(1)
            .returning(move |_| Ok(Some(attribute.clone())));

        repository
            .expect_update()
            .times(1)
            .returning(move |product| {
                assert_eq!(product.attribute_values().len(), 1);
                assert_eq!(product.attribute_values()[0].option_id(), Some(option_id));
                Ok(product)
            });

        let use_case =
            SetProductAttributeValue::new(Arc::new(repository), Arc::new(attribute_catalog));

        let result = use_case
            .execute(SetProductAttributeValueCommand {
                product_id,
                attribute_id,
                option_id: Some(option_id),
                value: None,
            })
            .await;

        let product = result.expect("Attribute value should be set");
        assert_eq!(product.attribute_values().len(), 1);
        assert_eq!(product.attribute_values()[0].option_id(), Some(option_id));
    }

    #[tokio::test]
    async fn should_replace_existing_attribute_value() {
        let attribute_id = AttributeId::new();
        let existing = ProductAttributeValue::with_value(attribute_id, "old value").unwrap();

        let mut product = product();
        product.add_attribute_value(existing).unwrap();
        let product_id = product.id();

        let option_id = AttributeOptionId::new();
        let attribute = select_snapshot(vec![(option_id, true)]);

        let mut repository = MockProductRepository::new();
        let mut attribute_catalog = MockAttributeCatalog::new();

        repository
            .expect_find_by_id()
            .times(1)
            .returning(move |_| Ok(Some(product.clone())));

        attribute_catalog
            .expect_find_attribute()
            .times(1)
            .returning(move |_| Ok(Some(attribute.clone())));

        repository
            .expect_update()
            .times(1)
            .returning(move |product| {
                assert_eq!(product.attribute_values().len(), 1);
                assert_eq!(product.attribute_values()[0].option_id(), Some(option_id));
                Ok(product)
            });

        let use_case =
            SetProductAttributeValue::new(Arc::new(repository), Arc::new(attribute_catalog));

        let result = use_case
            .execute(SetProductAttributeValueCommand {
                product_id,
                attribute_id,
                option_id: Some(option_id),
                value: None,
            })
            .await;

        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn should_return_product_not_found_when_product_does_not_exist() {
        let mut repository = MockProductRepository::new();
        let attribute_catalog = MockAttributeCatalog::new();

        repository
            .expect_find_by_id()
            .times(1)
            .returning(|_| Ok(None));

        let use_case =
            SetProductAttributeValue::new(Arc::new(repository), Arc::new(attribute_catalog));

        let result = use_case
            .execute(SetProductAttributeValueCommand {
                product_id: ProductId::new(),
                attribute_id: AttributeId::new(),
                option_id: Some(AttributeOptionId::new()),
                value: None,
            })
            .await;

        assert!(matches!(
            result,
            Err(SetProductAttributeValueError::ProductNotFound)
        ));
    }

    #[tokio::test]
    async fn should_return_option_required_for_free_value_on_select_attribute() {
        let product = product();
        let product_id = product.id();

        let attribute_id = AttributeId::new();
        let attribute = select_snapshot(vec![(AttributeOptionId::new(), true)]);

        let mut repository = MockProductRepository::new();
        let mut attribute_catalog = MockAttributeCatalog::new();

        repository
            .expect_find_by_id()
            .times(1)
            .returning(move |_| Ok(Some(product.clone())));

        attribute_catalog
            .expect_find_attribute()
            .times(1)
            .returning(move |_| Ok(Some(attribute.clone())));

        let use_case =
            SetProductAttributeValue::new(Arc::new(repository), Arc::new(attribute_catalog));

        let result = use_case
            .execute(SetProductAttributeValueCommand {
                product_id,
                attribute_id,
                option_id: None,
                value: Some("red".to_owned()),
            })
            .await;

        assert!(matches!(
            result,
            Err(SetProductAttributeValueError::AttributeValue(
                ProductAttributeValueValidationError::OptionRequired
            ))
        ));
    }

    #[tokio::test]
    async fn should_return_option_not_active_for_inactive_option() {
        let product = product();
        let product_id = product.id();

        let attribute_id = AttributeId::new();
        let active_option_id = AttributeOptionId::new();
        let inactive_option_id = AttributeOptionId::new();
        let attribute =
            select_snapshot(vec![(active_option_id, true), (inactive_option_id, false)]);

        let mut repository = MockProductRepository::new();
        let mut attribute_catalog = MockAttributeCatalog::new();

        repository
            .expect_find_by_id()
            .times(1)
            .returning(move |_| Ok(Some(product.clone())));

        attribute_catalog
            .expect_find_attribute()
            .times(1)
            .returning(move |_| Ok(Some(attribute.clone())));

        let use_case =
            SetProductAttributeValue::new(Arc::new(repository), Arc::new(attribute_catalog));

        let result = use_case
            .execute(SetProductAttributeValueCommand {
                product_id,
                attribute_id,
                option_id: Some(inactive_option_id),
                value: None,
            })
            .await;

        assert!(matches!(
            result,
            Err(SetProductAttributeValueError::AttributeValue(
                ProductAttributeValueValidationError::AttributeOptionNotActive
            ))
        ));
    }

    #[tokio::test]
    async fn should_return_concurrent_modification_when_product_was_modified() {
        let product = product();
        let product_id = product.id();

        let attribute_id = AttributeId::new();
        let option_id = AttributeOptionId::new();
        let attribute = select_snapshot(vec![(option_id, true)]);

        let mut repository = MockProductRepository::new();
        let mut attribute_catalog = MockAttributeCatalog::new();

        repository
            .expect_find_by_id()
            .times(1)
            .returning(move |_| Ok(Some(product.clone())));

        attribute_catalog
            .expect_find_attribute()
            .times(1)
            .returning(move |_| Ok(Some(attribute.clone())));

        repository
            .expect_update()
            .times(1)
            .returning(|_| Err(ProductRepositoryError::Conflict));

        let use_case =
            SetProductAttributeValue::new(Arc::new(repository), Arc::new(attribute_catalog));

        let result = use_case
            .execute(SetProductAttributeValueCommand {
                product_id,
                attribute_id,
                option_id: Some(option_id),
                value: None,
            })
            .await;

        assert!(matches!(
            result,
            Err(SetProductAttributeValueError::ConcurrentModification)
        ));
    }

    #[tokio::test]
    async fn should_normalize_boolean_attribute_value() {
        let product = product();
        let product_id = product.id();

        let attribute_id = AttributeId::new();
        let attribute = AttributeSnapshot {
            is_active: true,
            kind: AttributeValueKind::Boolean,
            options: Vec::new(),
        };

        let mut repository = MockProductRepository::new();
        let mut attribute_catalog = MockAttributeCatalog::new();

        repository
            .expect_find_by_id()
            .times(1)
            .returning(move |_| Ok(Some(product.clone())));

        attribute_catalog
            .expect_find_attribute()
            .times(1)
            .returning(move |_| Ok(Some(attribute.clone())));

        repository.expect_update().times(1).returning(|product| {
            assert_eq!(product.attribute_values()[0].value(), Some("true"));
            Ok(product)
        });

        let use_case =
            SetProductAttributeValue::new(Arc::new(repository), Arc::new(attribute_catalog));

        let result = use_case
            .execute(SetProductAttributeValueCommand {
                product_id,
                attribute_id,
                option_id: None,
                value: Some(" TRUE ".to_owned()),
            })
            .await;

        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn should_return_invalid_value_for_non_numeric_number_attribute() {
        let product = product();
        let product_id = product.id();

        let attribute_id = AttributeId::new();
        let attribute = AttributeSnapshot {
            is_active: true,
            kind: AttributeValueKind::Number,
            options: Vec::new(),
        };

        let mut repository = MockProductRepository::new();
        let mut attribute_catalog = MockAttributeCatalog::new();

        repository
            .expect_find_by_id()
            .times(1)
            .returning(move |_| Ok(Some(product.clone())));

        attribute_catalog
            .expect_find_attribute()
            .times(1)
            .returning(move |_| Ok(Some(attribute.clone())));

        let use_case =
            SetProductAttributeValue::new(Arc::new(repository), Arc::new(attribute_catalog));

        let result = use_case
            .execute(SetProductAttributeValueCommand {
                product_id,
                attribute_id,
                option_id: None,
                value: Some("not-a-number".to_owned()),
            })
            .await;

        assert!(matches!(
            result,
            Err(SetProductAttributeValueError::AttributeValue(
                ProductAttributeValueValidationError::InvalidValue
            ))
        ));
    }
}

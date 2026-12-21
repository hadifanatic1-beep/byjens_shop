use std::sync::Arc;

use chrono::Utc;
use thiserror::Error;

use crate::features::{
    attribute::application::ports::AttributeRepository,
    product::{
        application::{
            dtos::ProductAttributeValueInput,
            ports::{ProductRepository, ProductRepositoryError},
            use_cases::attribute_value_validation::{
                ProductAttributeValueValidationError, build_product_attribute_values,
            },
        },
        domain::{Product, ProductError, ProductId},
    },
};

pub struct CreateProduct {
    repository: Arc<dyn ProductRepository>,
    attribute_repository: Arc<dyn AttributeRepository>,
}

impl CreateProduct {
    pub fn new(
        repository: Arc<dyn ProductRepository>,
        attribute_repository: Arc<dyn AttributeRepository>,
    ) -> Self {
        Self {
            repository,
            attribute_repository,
        }
    }

    pub async fn execute(
        &self,
        command: CreateProductCommand,
    ) -> Result<ProductId, CreateProductError> {
        let mut product = Product::create(
            ProductId::new(),
            command.title_fa,
            command.title_en,
            command.slug,
            command.description,
            Utc::now(),
        )?;

        let attribute_values = build_product_attribute_values(
            self.attribute_repository.as_ref(),
            command.attribute_values,
        )
        .await?;

        for value in attribute_values {
            product.add_attribute_value(value)?;
        }

        let id = product.id();

        self.repository.insert(product).await?;

        Ok(id)
    }
}

pub struct CreateProductCommand {
    pub title_fa: String,
    pub title_en: String,
    pub slug: String,
    pub description: Option<String>,
    pub attribute_values: Vec<ProductAttributeValueInput>,
}

#[derive(Debug, Error)]
pub enum CreateProductError {
    #[error(transparent)]
    Domain(#[from] ProductError),

    #[error(transparent)]
    AttributeValue(#[from] ProductAttributeValueValidationError),

    #[error("Product slug already exists")]
    DuplicateSlug,

    #[error("Unexpected error during product creation: {0}")]
    Unexpected(#[source] ProductRepositoryError),
}

impl From<ProductRepositoryError> for CreateProductError {
    fn from(error: ProductRepositoryError) -> Self {
        match error {
            ProductRepositoryError::DuplicateSlug => Self::DuplicateSlug,
            other => Self::Unexpected(other),
        }
    }
}

#[cfg(test)]
mod tests {
    use chrono::Utc;

    use super::*;
    use crate::features::{
        attribute::{
            application::MockAttributeRepository,
            domain::{
                Attribute, AttributeCode, AttributeDataType, AttributeId, AttributeTitleEn,
                AttributeTitleFa,
            },
        },
        product::application::{MockProductRepository, ports::ProductRepositoryError},
    };

    fn text_attribute(id: AttributeId) -> Attribute {
        let now = Utc::now();
        let attribute = Attribute::create(
            id,
            AttributeCode::new("warranty").unwrap(),
            AttributeTitleFa::new("گارانتی").unwrap(),
            AttributeTitleEn::new("Warranty").unwrap(),
            None,
            AttributeDataType::Text,
            None,
            now,
        )
        .unwrap();

        let mut attribute = attribute;
        attribute.activate(now).unwrap();
        attribute
    }

    fn command(attribute_values: Vec<ProductAttributeValueInput>) -> CreateProductCommand {
        CreateProductCommand {
            title_fa: "گوشی هوشمند".to_owned(),
            title_en: "Smartphone".to_owned(),
            slug: "smartphone".to_owned(),
            description: None,
            attribute_values,
        }
    }

    #[tokio::test]
    async fn should_create_product_without_attribute_values() {
        let mut repository = MockProductRepository::new();
        let attribute_repository = MockAttributeRepository::new();

        repository.expect_insert().times(1).returning(|product| {
            assert!(product.attribute_values().is_empty());
            Ok(())
        });

        let use_case = CreateProduct::new(Arc::new(repository), Arc::new(attribute_repository));

        let result = use_case.execute(command(Vec::new())).await;

        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn should_create_product_with_validated_attribute_values() {
        let attribute_id = AttributeId::new();
        let attribute = text_attribute(attribute_id);

        let mut repository = MockProductRepository::new();
        let mut attribute_repository = MockAttributeRepository::new();

        attribute_repository
            .expect_find_by_id()
            .times(1)
            .returning(move |_| Ok(Some(attribute.clone())));

        repository.expect_insert().times(1).returning(|product| {
            assert_eq!(product.attribute_values().len(), 1);
            assert_eq!(
                product.attribute_values()[0].value(),
                Some("18 months warranty")
            );
            Ok(())
        });

        let use_case = CreateProduct::new(Arc::new(repository), Arc::new(attribute_repository));

        let result = use_case
            .execute(command(vec![ProductAttributeValueInput::with_value(
                attribute_id,
                "18 months warranty",
            )]))
            .await;

        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn should_return_attribute_not_found_when_attribute_does_not_exist() {
        let repository = MockProductRepository::new();
        let mut attribute_repository = MockAttributeRepository::new();

        attribute_repository
            .expect_find_by_id()
            .times(1)
            .returning(|_| Ok(None));

        let use_case = CreateProduct::new(Arc::new(repository), Arc::new(attribute_repository));

        let attribute_id = AttributeId::new();
        let result = use_case
            .execute(command(vec![ProductAttributeValueInput::with_value(
                attribute_id,
                "18 months warranty",
            )]))
            .await;

        assert!(matches!(
            result,
            Err(CreateProductError::AttributeValue(
                ProductAttributeValueValidationError::AttributeNotFound
            ))
        ));
    }

    #[tokio::test]
    async fn should_return_duplicate_slug_when_slug_already_exists() {
        let mut repository = MockProductRepository::new();
        let attribute_repository = MockAttributeRepository::new();

        repository
            .expect_insert()
            .times(1)
            .returning(|_| Err(ProductRepositoryError::DuplicateSlug));

        let use_case = CreateProduct::new(Arc::new(repository), Arc::new(attribute_repository));

        let result = use_case.execute(command(Vec::new())).await;

        assert!(matches!(result, Err(CreateProductError::DuplicateSlug)));
    }
}

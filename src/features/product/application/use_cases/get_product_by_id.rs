use std::sync::Arc;

use thiserror::Error;

use crate::features::product::{
    application::{
        ProductDetails, VariantEnrichmentError, attach_enriched_variants,
        ports::{
            AttributeCatalog, AttributeCatalogError, ProductRepository, ProductRepositoryError,
            ProductVariantRepository, ProductVariantRepositoryError,
        },
    },
    domain::ProductId,
};

pub struct GetProductById {
    repository: Arc<dyn ProductRepository>,
    variant_repository: Arc<dyn ProductVariantRepository>,
    attribute_catalog: Arc<dyn AttributeCatalog>,
}

impl GetProductById {
    pub fn new(
        repository: Arc<dyn ProductRepository>,
        variant_repository: Arc<dyn ProductVariantRepository>,
        attribute_catalog: Arc<dyn AttributeCatalog>,
    ) -> Self {
        Self {
            repository,
            variant_repository,
            attribute_catalog,
        }
    }

    pub async fn execute(
        &self,
        id: ProductId,
    ) -> Result<Option<ProductDetails>, GetProductByIdError> {
        let product = self
            .repository
            .find_by_id(id)
            .await
            .map_err(GetProductByIdError::Unexpected)?;

        match product {
            Some(product) => {
                let mut details =
                    ProductDetails::from_product(product, self.attribute_catalog.as_ref())
                        .await
                        .map_err(GetProductByIdError::AttributeDetailsUnavailable)?;

                attach_enriched_variants(
                    &mut details,
                    self.variant_repository.as_ref(),
                    self.attribute_catalog.as_ref(),
                )
                .await
                .map_err(|error| match error {
                    VariantEnrichmentError::Repository(source) => {
                        GetProductByIdError::VariantsUnavailable(source)
                    }
                    VariantEnrichmentError::Catalog(source) => {
                        GetProductByIdError::AttributeDetailsUnavailable(source)
                    }
                })?;

                Ok(Some(details))
            }
            None => Ok(None),
        }
    }
}

#[derive(Debug, Error)]
pub enum GetProductByIdError {
    #[error("Unexpected error while retrieving product")]
    Unexpected(#[source] ProductRepositoryError),

    #[error("Failed to load attribute details")]
    AttributeDetailsUnavailable(#[source] AttributeCatalogError),

    #[error("Failed to load product variants")]
    VariantsUnavailable(#[source] ProductVariantRepositoryError),
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use chrono::Utc;
    use mockall::predicate::eq;

    use super::*;
    use crate::{
        features::product::{
            application::{
                ProductMode,
                ports::{
                    AttributeCatalogDetails, AttributeCatalogOptionDetails, MockAttributeCatalog,
                    MockProductRepository, MockProductVariantRepository,
                },
            },
            domain::{Product, ProductVariant, ProductVariantId, VariantAttributeOption},
        },
        shared::kernel::{
            AttributeId, AttributeOptionId, ProductTypeAxisConfigVersionId, ProductTypeId,
        },
    };

    fn stored_variant(product_id: ProductId) -> ProductVariant {
        ProductVariant::create(
            ProductVariantId::new(),
            product_id,
            None,
            100,
            1,
            vec![VariantAttributeOption {
                attribute_id: AttributeId::new(),
                option_id: AttributeOptionId::new(),
            }],
            Utc::now(),
        )
        .unwrap()
    }

    #[tokio::test]
    async fn returns_product_with_enriched_variants_attached() {
        let product = Product::create(
            ProductId::new(),
            "گوشی هوشمند",
            "Smartphone",
            "smartphone",
            None,
            ProductTypeId::new(),
            ProductTypeAxisConfigVersionId::new(),
            Utc::now(),
        )
        .unwrap();
        let product_id = product.id();

        let variant = stored_variant(product_id);
        let attribute_id = variant.combination()[0].attribute_id;
        let option_id = variant.combination()[0].option_id;

        let mut repository = MockProductRepository::new();
        repository
            .expect_find_by_id()
            .with(eq(product_id))
            .times(1)
            .returning(move |_| Ok(Some(product.clone())));

        let mut variant_repository = MockProductVariantRepository::new();
        variant_repository
            .expect_list_by_product()
            .with(eq(product_id))
            .times(1)
            .returning(move |_| Ok(vec![variant.clone()]));

        let mut catalog = MockAttributeCatalog::new();
        catalog
            .expect_attribute_details()
            .times(1)
            .returning(move |_| {
                Ok(HashMap::from([(
                    attribute_id,
                    AttributeCatalogDetails {
                        code: "color".to_owned(),
                        title_fa: "رنگ".to_owned(),
                        title_en: "Color".to_owned(),
                        data_type: "select".to_owned(),
                        unit: None,
                        options: vec![AttributeCatalogOptionDetails {
                            id: option_id,
                            code: "red".to_owned(),
                            title_fa: "قرمز".to_owned(),
                            title_en: "Red".to_owned(),
                        }],
                    },
                )]))
            });

        let use_case = GetProductById::new(
            Arc::new(repository),
            Arc::new(variant_repository),
            Arc::new(catalog),
        );

        let details = use_case
            .execute(product_id)
            .await
            .expect("product loads")
            .expect("product exists");

        assert_eq!(details.mode, ProductMode::Variable);
        assert_eq!(details.variants.len(), 1);
        let option = &details.variants[0].options[0];
        assert_eq!(
            option
                .attribute
                .as_ref()
                .expect("nested attribute resolved")
                .code,
            "color"
        );
        assert_eq!(
            option.option.as_ref().expect("nested option resolved").code,
            "red"
        );
    }
}

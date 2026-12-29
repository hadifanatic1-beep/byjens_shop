use std::sync::Arc;

use thiserror::Error;

use crate::features::product::{
    application::{
        ProductVariantDetails, enrich_product_variants,
        ports::{
            AttributeCatalog, AttributeCatalogError, ProductVariantRepository,
            ProductVariantRepositoryError,
        },
    },
    domain::{ProductId, ProductVariantId},
};

#[derive(Debug, Error)]
pub enum GetProductVariantError {
    #[error("Product variant not found")]
    VariantNotFound,

    #[error("Unexpected error while loading the product variant")]
    Repository(#[source] ProductVariantRepositoryError),

    #[error("Failed to load attribute details")]
    AttributeDetailsUnavailable(#[source] AttributeCatalogError),
}

pub struct GetProductVariant {
    variant_repository: Arc<dyn ProductVariantRepository>,
    attribute_catalog: Arc<dyn AttributeCatalog>,
}

impl GetProductVariant {
    pub fn new(
        variant_repository: Arc<dyn ProductVariantRepository>,
        attribute_catalog: Arc<dyn AttributeCatalog>,
    ) -> Self {
        Self {
            variant_repository,
            attribute_catalog,
        }
    }

    /// Returns the variant with nested attribute/option details
    /// resolved through the catalog (one batched call).
    pub async fn execute(
        &self,
        product_id: ProductId,
        variant_id: ProductVariantId,
    ) -> Result<ProductVariantDetails, GetProductVariantError> {
        let variant = self
            .variant_repository
            .find_by_id(product_id, variant_id)
            .await
            .map_err(GetProductVariantError::Repository)?
            .ok_or(GetProductVariantError::VariantNotFound)?;

        let mut details = enrich_product_variants(self.attribute_catalog.as_ref(), vec![variant])
            .await
            .map_err(GetProductVariantError::AttributeDetailsUnavailable)?;

        Ok(details
            .pop()
            .expect("one variant in, one enriched variant out"))
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use chrono::Utc;
    use mockall::predicate::eq;

    use super::*;
    use crate::{
        features::product::{
            application::ports::{
                AttributeCatalogDetails, AttributeCatalogOptionDetails, MockAttributeCatalog,
                MockProductVariantRepository,
            },
            domain::{ProductVariant, VariantAttributeOption},
        },
        shared::kernel::{AttributeId, AttributeOptionId},
    };

    fn variant(product_id: ProductId) -> ProductVariant {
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
    async fn returns_variant_with_nested_details_from_catalog() {
        let product_id = ProductId::new();
        let variant = variant(product_id);
        let variant_id = variant.id();
        let attribute_id = variant.combination()[0].attribute_id;
        let option_id = variant.combination()[0].option_id;

        let mut variant_repository = MockProductVariantRepository::new();
        variant_repository
            .expect_find_by_id()
            .with(eq(product_id), eq(variant_id))
            .times(1)
            .returning(move |_, _| Ok(Some(variant.clone())));

        let mut catalog = MockAttributeCatalog::new();
        catalog
            .expect_attribute_details()
            .with(eq(vec![attribute_id]))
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

        let use_case = GetProductVariant::new(Arc::new(variant_repository), Arc::new(catalog));

        let details = use_case
            .execute(product_id, variant_id)
            .await
            .expect("enriched variant loads");

        assert_eq!(details.id, variant_id);
        assert_eq!(details.options.len(), 1);
        assert_eq!(
            details.options[0]
                .attribute
                .as_ref()
                .expect("nested attribute resolved")
                .code,
            "color"
        );
        assert_eq!(
            details.options[0]
                .option
                .as_ref()
                .expect("nested option resolved")
                .code,
            "red"
        );
    }

    #[tokio::test]
    async fn catalog_failure_is_reported_for_reads() {
        let product_id = ProductId::new();
        let variant = variant(product_id);
        let variant_id = variant.id();

        let mut variant_repository = MockProductVariantRepository::new();
        variant_repository
            .expect_find_by_id()
            .with(eq(product_id), eq(variant_id))
            .times(1)
            .returning(move |_, _| Ok(Some(variant.clone())));

        let mut catalog = MockAttributeCatalog::new();
        catalog
            .expect_attribute_details()
            .times(1)
            .returning(|_| {
                Err(AttributeCatalogError::Storage("catalog down".into()))
            });

        let use_case = GetProductVariant::new(Arc::new(variant_repository), Arc::new(catalog));

        let result = use_case.execute(product_id, variant_id).await;

        assert!(matches!(
            result,
            Err(GetProductVariantError::AttributeDetailsUnavailable(_))
        ));
    }
}

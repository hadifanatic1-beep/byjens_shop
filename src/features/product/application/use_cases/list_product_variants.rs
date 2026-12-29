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
    domain::{ProductId, ProductVariant},
};

#[derive(Debug, Error)]
pub enum ListProductVariantsError {
    #[error("Unexpected error while loading product variants")]
    Repository(#[source] ProductVariantRepositoryError),

    #[error("Failed to load attribute details")]
    AttributeDetailsUnavailable(#[source] AttributeCatalogError),
}

pub struct ListProductVariants {
    variant_repository: Arc<dyn ProductVariantRepository>,
    attribute_catalog: Arc<dyn AttributeCatalog>,
}

impl ListProductVariants {
    pub fn new(
        variant_repository: Arc<dyn ProductVariantRepository>,
        attribute_catalog: Arc<dyn AttributeCatalog>,
    ) -> Self {
        Self {
            variant_repository,
            attribute_catalog,
        }
    }

    /// Returns the product's variants with nested
    /// attribute/option details resolved through the catalog
    /// (one batched call for the whole list).
    pub async fn execute(
        &self,
        product_id: ProductId,
    ) -> Result<Vec<ProductVariantDetails>, ListProductVariantsError> {
        let variants = self
            .variant_repository
            .list_by_product(product_id)
            .await
            .map_err(ListProductVariantsError::Repository)?;

        enrich_product_variants(self.attribute_catalog.as_ref(), variants)
            .await
            .map_err(ListProductVariantsError::AttributeDetailsUnavailable)
    }

    /// Batch read used when embedding variants into product
    /// responses: one query for many products instead of one per
    /// product. Returns raw domain variants because enrichment
    /// is applied batched across the whole page by the product
    /// query use cases.
    pub async fn execute_for_products(
        &self,
        product_ids: &[ProductId],
    ) -> Result<Vec<ProductVariant>, ListProductVariantsError> {
        self.variant_repository
            .list_by_products(product_ids)
            .await
            .map_err(ListProductVariantsError::Repository)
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
            domain::{ProductVariantId, VariantAttributeOption},
        },
        shared::kernel::{AttributeId, AttributeOptionId},
    };

    #[tokio::test]
    async fn returns_variants_with_nested_details_from_one_catalog_call() {
        let product_id = ProductId::new();
        let attribute_id = AttributeId::new();
        let option_id = AttributeOptionId::new();

        let variant = ProductVariant::create(
            ProductVariantId::new(),
            product_id,
            None,
            100,
            1,
            vec![VariantAttributeOption {
                attribute_id,
                option_id,
            }],
            Utc::now(),
        )
        .unwrap();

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

        let use_case = ListProductVariants::new(Arc::new(variant_repository), Arc::new(catalog));

        let details = use_case
            .execute(product_id)
            .await
            .expect("variants load");

        assert_eq!(details.len(), 1);
        assert_eq!(
            details[0].options[0]
                .attribute
                .as_ref()
                .expect("nested attribute resolved")
                .code,
            "color"
        );
    }
}

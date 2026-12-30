use std::sync::Arc;

use thiserror::Error;

use crate::{
    features::product::application::{
        ProductDetails, ProductListFilter, VariantEnrichmentError,
        attach_enriched_variants_to_products,
        ports::{
            AttributeCatalog, AttributeCatalogError, ProductRepository, ProductRepositoryError,
            ProductVariantRepository, ProductVariantRepositoryError,
        },
    },
    shared::pagination::PaginatedResult,
};

pub struct ListProducts {
    repository: Arc<dyn ProductRepository>,
    variant_repository: Arc<dyn ProductVariantRepository>,
    attribute_catalog: Arc<dyn AttributeCatalog>,
}

impl ListProducts {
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
        filter: ProductListFilter,
    ) -> Result<PaginatedResult<ProductDetails>, ListProductsError> {
        let result = self
            .repository
            .list(filter)
            .await
            .map_err(ListProductsError::Unexpected)?;

        let mut items =
            ProductDetails::from_products(result.items, self.attribute_catalog.as_ref())
                .await
                .map_err(ListProductsError::AttributeDetailsUnavailable)?;

        attach_enriched_variants_to_products(
            &mut items,
            self.variant_repository.as_ref(),
            self.attribute_catalog.as_ref(),
        )
        .await
        .map_err(|error| match error {
            VariantEnrichmentError::Repository(source) => {
                ListProductsError::VariantsUnavailable(source)
            }
            VariantEnrichmentError::Catalog(source) => {
                ListProductsError::AttributeDetailsUnavailable(source)
            }
        })?;

        Ok(PaginatedResult {
            items,
            total: result.total,
            page: result.page,
            per_page: result.per_page,
        })
    }
}

#[derive(Debug, Error)]
pub enum ListProductsError {
    #[error("Unexpected error while listing products")]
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
            domain::{
                Product, ProductId, ProductVariant, ProductVariantId, VariantAttributeOption,
            },
        },
        shared::{
            kernel::{
                AttributeId, AttributeOptionId, ProductTypeAxisConfigVersionId, ProductTypeId,
            },
            pagination::Pagination,
        },
    };

    fn stored_product(slug: &str) -> Product {
        Product::create(
            ProductId::new(),
            "گوشی هوشمند",
            "Smartphone",
            slug,
            None,
            ProductTypeId::new(),
            ProductTypeAxisConfigVersionId::new(),
            Utc::now(),
        )
        .unwrap()
    }

    fn stored_variant(
        product_id: ProductId,
        attribute_id: AttributeId,
        option_id: AttributeOptionId,
    ) -> ProductVariant {
        ProductVariant::create(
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
        .unwrap()
    }

    #[tokio::test]
    async fn attaches_variants_in_one_batch_for_the_whole_page() {
        let first = stored_product("first-product");
        let second = stored_product("second-product");
        let first_id = first.id();
        let second_id = second.id();

        let axis = AttributeId::new();
        let option = AttributeOptionId::new();
        let first_variant = stored_variant(first_id, axis, option);
        let second_variant = stored_variant(second_id, axis, option);

        let mut repository = MockProductRepository::new();
        repository.expect_list().times(1).returning(move |_| {
            Ok(PaginatedResult {
                items: vec![first.clone(), second.clone()],
                total: 2,
                page: 1,
                per_page: 20,
            })
        });

        // Exactly one batched read for the page (no N+1) and one
        // deduped catalog call for both variants' shared axis.
        let mut variant_repository = MockProductVariantRepository::new();
        variant_repository
            .expect_list_by_products()
            .times(1)
            .returning(move |_| Ok(vec![first_variant.clone(), second_variant.clone()]));

        let mut catalog = MockAttributeCatalog::new();
        catalog
            .expect_attribute_details()
            .times(1)
            .returning(move |_| {
                Ok(HashMap::from([(
                    axis,
                    AttributeCatalogDetails {
                        code: "color".to_owned(),
                        title_fa: "رنگ".to_owned(),
                        title_en: "Color".to_owned(),
                        data_type: "select".to_owned(),
                        unit: None,
                        options: vec![AttributeCatalogOptionDetails {
                            id: option,
                            code: "red".to_owned(),
                            title_fa: "قرمز".to_owned(),
                            title_en: "Red".to_owned(),
                        }],
                    },
                )]))
            });

        let use_case = ListProducts::new(
            Arc::new(repository),
            Arc::new(variant_repository),
            Arc::new(catalog),
        );

        let result = use_case
            .execute(ProductListFilter {
                pagination: Pagination::new(Some(1), Some(20)),
                category_id: None,
                search: None,
            })
            .await
            .expect("products load");

        assert_eq!(result.items.len(), 2);

        assert_eq!(result.items[0].id, first_id);
        assert_eq!(result.items[0].mode, ProductMode::Variable);
        assert_eq!(result.items[0].variants.len(), 1);
        assert_eq!(result.items[0].variants[0].product_id, first_id);
        assert_eq!(
            result.items[0].variants[0].options[0]
                .option
                .as_ref()
                .expect("nested option resolved")
                .code,
            "red"
        );

        assert_eq!(result.items[1].id, second_id);
        assert_eq!(result.items[1].mode, ProductMode::Variable);
        assert_eq!(result.items[1].variants.len(), 1);
        assert_eq!(result.items[1].variants[0].product_id, second_id);
    }
}

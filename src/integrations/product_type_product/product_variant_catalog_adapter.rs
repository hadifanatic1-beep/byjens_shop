use std::sync::Arc;

use async_trait::async_trait;

use crate::{
    features::{
        product::application::ports::ProductVariantRepository,
        product_type::application::ports::{ProductVariantCatalog, ProductVariantCatalogError},
    },
    shared::kernel::ProductTypeId,
};

/// Anti-corruption adapter between Product type's outbound
/// `ProductVariantCatalog` port and Product's variant repository.
/// Kept outside both features at the composition boundary.
pub struct ProductVariantCatalogAdapter {
    variant_repository: Arc<dyn ProductVariantRepository>,
}

impl ProductVariantCatalogAdapter {
    pub fn new(variant_repository: Arc<dyn ProductVariantRepository>) -> Self {
        Self {
            variant_repository,
        }
    }
}

#[async_trait]
impl ProductVariantCatalog for ProductVariantCatalogAdapter {
    async fn has_variants_for_product_type(
        &self,
        product_type_id: ProductTypeId,
    ) -> Result<bool, ProductVariantCatalogError> {
        self.variant_repository
            .has_variants_for_product_type(product_type_id)
            .await
            .map_err(|error| error.to_string())
            .map_err(ProductVariantCatalogError::Storage)
    }
}

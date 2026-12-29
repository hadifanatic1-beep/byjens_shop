use std::sync::Arc;

use crate::features::product::application::{
    AttributeCatalog, CreateProduct, CreateProductVariant, DeleteProduct, DeleteProductVariant,
    GetProductById, GetProductBySlug, GetProductVariant, ListProductVariants, ListProducts,
    ProductRepository, ProductTypeCatalog, ProductVariantRepository, RemoveProductAttributeValue,
    SetProductAttributeValue, UpdateProductDetails, UpdateProductVariant,
};

#[derive(Clone)]
pub struct ProductState {
    pub create_product: Arc<CreateProduct>,
    pub create_product_variant: Arc<CreateProductVariant>,
    pub delete_product: Arc<DeleteProduct>,
    pub delete_product_variant: Arc<DeleteProductVariant>,
    pub get_product_by_id: Arc<GetProductById>,
    pub get_product_by_slug: Arc<GetProductBySlug>,
    pub get_product_variant: Arc<GetProductVariant>,
    pub list_product_variants: Arc<ListProductVariants>,
    pub list_products: Arc<ListProducts>,
    pub remove_product_attribute_value: Arc<RemoveProductAttributeValue>,
    pub set_product_attribute_value: Arc<SetProductAttributeValue>,
    pub update_product_details: Arc<UpdateProductDetails>,
    pub update_product_variant: Arc<UpdateProductVariant>,
    /// Exposed for presentation-layer enrichment of variant
    /// responses (nested attribute/option details); use cases keep
    /// their own clones.
    pub attribute_catalog: Arc<dyn AttributeCatalog>,
}

impl ProductState {
    pub fn new(
        repository: Arc<dyn ProductRepository>,
        variant_repository: Arc<dyn ProductVariantRepository>,
        attribute_catalog: Arc<dyn AttributeCatalog>,
        product_type_catalog: Arc<dyn ProductTypeCatalog>,
    ) -> Self {
        Self {
            create_product: Arc::new(CreateProduct::new(
                Arc::clone(&repository),
                Arc::clone(&attribute_catalog),
                Arc::clone(&product_type_catalog),
            )),
            create_product_variant: Arc::new(CreateProductVariant::new(
                Arc::clone(&repository),
                Arc::clone(&variant_repository),
                Arc::clone(&attribute_catalog),
                Arc::clone(&product_type_catalog),
            )),
            delete_product: Arc::new(DeleteProduct::new(Arc::clone(&repository))),
            delete_product_variant: Arc::new(DeleteProductVariant::new(Arc::clone(
                &variant_repository,
            ))),
            get_product_by_id: Arc::new(GetProductById::new(
                Arc::clone(&repository),
                Arc::clone(&attribute_catalog),
            )),
            get_product_by_slug: Arc::new(GetProductBySlug::new(
                Arc::clone(&repository),
                Arc::clone(&attribute_catalog),
            )),
            get_product_variant: Arc::new(GetProductVariant::new(Arc::clone(&variant_repository))),
            list_product_variants: Arc::new(ListProductVariants::new(Arc::clone(
                &variant_repository,
            ))),
            list_products: Arc::new(ListProducts::new(
                Arc::clone(&repository),
                Arc::clone(&attribute_catalog),
            )),
            remove_product_attribute_value: Arc::new(RemoveProductAttributeValue::new(
                Arc::clone(&repository),
                Arc::clone(&attribute_catalog),
                Arc::clone(&product_type_catalog),
            )),
            set_product_attribute_value: Arc::new(SetProductAttributeValue::new(
                Arc::clone(&repository),
                Arc::clone(&attribute_catalog),
                Arc::clone(&product_type_catalog),
            )),
            update_product_details: Arc::new(UpdateProductDetails::new(
                repository,
                Arc::clone(&attribute_catalog),
                product_type_catalog,
            )),
            update_product_variant: Arc::new(UpdateProductVariant::new(variant_repository)),
            attribute_catalog,
        }
    }
}

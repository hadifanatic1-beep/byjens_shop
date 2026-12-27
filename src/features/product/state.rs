use std::sync::Arc;

use crate::features::product::application::{
    AttributeCatalog, CreateProduct, DeleteProduct, GetProductById, GetProductBySlug, ListProducts,
    ProductRepository, ProductTypeCatalog, RemoveProductAttributeValue, SetProductAttributeValue,
    UpdateProductDetails,
};

#[derive(Clone)]
pub struct ProductState {
    pub create_product: Arc<CreateProduct>,
    pub delete_product: Arc<DeleteProduct>,
    pub get_product_by_id: Arc<GetProductById>,
    pub get_product_by_slug: Arc<GetProductBySlug>,
    pub list_products: Arc<ListProducts>,
    pub remove_product_attribute_value: Arc<RemoveProductAttributeValue>,
    pub set_product_attribute_value: Arc<SetProductAttributeValue>,
    pub update_product_details: Arc<UpdateProductDetails>,
}

impl ProductState {
    pub fn new(
        repository: Arc<dyn ProductRepository>,
        attribute_catalog: Arc<dyn AttributeCatalog>,
        product_type_catalog: Arc<dyn ProductTypeCatalog>,
    ) -> Self {
        Self {
            create_product: Arc::new(CreateProduct::new(
                Arc::clone(&repository),
                Arc::clone(&attribute_catalog),
                Arc::clone(&product_type_catalog),
            )),
            delete_product: Arc::new(DeleteProduct::new(Arc::clone(&repository))),
            get_product_by_id: Arc::new(GetProductById::new(
                Arc::clone(&repository),
                Arc::clone(&attribute_catalog),
            )),
            get_product_by_slug: Arc::new(GetProductBySlug::new(
                Arc::clone(&repository),
                Arc::clone(&attribute_catalog),
            )),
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
                attribute_catalog,
            )),
        }
    }
}

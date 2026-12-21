use std::sync::Arc;

use crate::features::product::application::{
    CreateProduct, DeleteProduct, GetProductById, GetProductBySlug, ListProducts,
    ProductRepository, UpdateProductDetails,
};

#[derive(Clone)]
pub struct ProductState {
    pub create_product: Arc<CreateProduct>,
    pub delete_product: Arc<DeleteProduct>,
    pub get_product_by_id: Arc<GetProductById>,
    pub get_product_by_slug: Arc<GetProductBySlug>,
    pub list_products: Arc<ListProducts>,
    pub update_product_details: Arc<UpdateProductDetails>,
}

impl ProductState {
    pub fn new(repository: Arc<dyn ProductRepository>) -> Self {
        Self {
            create_product: Arc::new(CreateProduct::new(Arc::clone(&repository))),
            delete_product: Arc::new(DeleteProduct::new(Arc::clone(&repository))),
            get_product_by_id: Arc::new(GetProductById::new(Arc::clone(&repository))),
            get_product_by_slug: Arc::new(GetProductBySlug::new(Arc::clone(&repository))),
            list_products: Arc::new(ListProducts::new(Arc::clone(&repository))),
            update_product_details: Arc::new(UpdateProductDetails::new(Arc::clone(&repository))),
        }
    }
}

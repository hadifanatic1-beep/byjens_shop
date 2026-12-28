use std::sync::Arc;

use crate::features::product_type::application::{
    ActivateProductType, ArchiveProductType, AttachAttributeToProductType, CreateProductType,
    DetachAttributeFromProductType, GetProductTypeByCode, GetProductTypeById,
    ListProductTypeAttributes, ListProductTypes, UpdateProductTypeDetails,
    ports::{
        AttributeCatalog, ProductTypeReadRepository, ProductTypeRepository, ProductVariantCatalog,
    },
};

#[derive(Clone)]
pub struct ProductTypeState {
    pub activate_product_type: Arc<ActivateProductType>,
    pub archive_product_type: Arc<ArchiveProductType>,
    pub attach_attribute_to_product_type: Arc<AttachAttributeToProductType>,
    pub create_product_type: Arc<CreateProductType>,
    pub detach_attribute_from_product_type: Arc<DetachAttributeFromProductType>,
    pub get_product_type_by_code: Arc<GetProductTypeByCode>,
    pub get_product_type_by_id: Arc<GetProductTypeById>,
    pub list_product_type_attributes: Arc<ListProductTypeAttributes>,
    pub update_product_type_details: Arc<UpdateProductTypeDetails>,
}

#[derive(Clone)]
pub struct ProductTypeReaderState {
    pub list_product_types: Arc<ListProductTypes>,
}

impl ProductTypeState {
    pub fn new(
        repository: Arc<dyn ProductTypeRepository>,
        attribute_catalog: Arc<dyn AttributeCatalog>,
        variant_guard: Arc<dyn ProductVariantCatalog>,
    ) -> Self {
        Self {
            activate_product_type: Arc::new(ActivateProductType::new(Arc::clone(&repository))),
            archive_product_type: Arc::new(ArchiveProductType::new(Arc::clone(&repository))),
            attach_attribute_to_product_type: Arc::new(AttachAttributeToProductType::new(
                Arc::clone(&repository),
                Arc::clone(&attribute_catalog),
                Arc::clone(&variant_guard),
            )),
            create_product_type: Arc::new(CreateProductType::new(Arc::clone(&repository))),
            detach_attribute_from_product_type: Arc::new(DetachAttributeFromProductType::new(
                Arc::clone(&repository),
                variant_guard,
            )),
            get_product_type_by_code: Arc::new(GetProductTypeByCode::new(Arc::clone(&repository))),
            get_product_type_by_id: Arc::new(GetProductTypeById::new(Arc::clone(&repository))),
            list_product_type_attributes: Arc::new(ListProductTypeAttributes::new(
                Arc::clone(&repository),
                attribute_catalog,
            )),
            update_product_type_details: Arc::new(UpdateProductTypeDetails::new(repository)),
        }
    }
}

impl ProductTypeReaderState {
    pub fn new(repository: Arc<dyn ProductTypeReadRepository>) -> Self {
        Self {
            list_product_types: Arc::new(ListProductTypes::new(repository)),
        }
    }
}

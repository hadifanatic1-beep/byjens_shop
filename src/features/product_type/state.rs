use std::sync::Arc;

use crate::features::product_type::application::{
    ActivateProductType, AddAxisToAxisConfig, ArchiveProductType, AttachAttributeToProductType,
    CreateAxisConfigDraft, CreateProductType, DetachAttributeFromProductType, GetAxisConfigVersion,
    GetCurrentAxisConfigVersion, GetProductTypeByCode, GetProductTypeById, ListAxisConfigVersions,
    ListProductTypeAttributes, ListProductTypes, RemoveAxisFromAxisConfig, SealAxisConfigVersion,
    UpdateProductTypeDetails,
    ports::{
        AttributeCatalog, AxisConfigRepository, ProductTypeReadRepository, ProductTypeRepository,
    },
};

#[derive(Clone)]
pub struct ProductTypeState {
    pub activate_product_type: Arc<ActivateProductType>,
    pub add_axis_to_axis_config: Arc<AddAxisToAxisConfig>,
    pub archive_product_type: Arc<ArchiveProductType>,
    pub attach_attribute_to_product_type: Arc<AttachAttributeToProductType>,
    pub create_axis_config_draft: Arc<CreateAxisConfigDraft>,
    pub create_product_type: Arc<CreateProductType>,
    pub detach_attribute_from_product_type: Arc<DetachAttributeFromProductType>,
    pub get_product_type_by_code: Arc<GetProductTypeByCode>,
    pub get_product_type_by_id: Arc<GetProductTypeById>,
    pub list_product_type_attributes: Arc<ListProductTypeAttributes>,
    pub remove_axis_from_axis_config: Arc<RemoveAxisFromAxisConfig>,
    pub seal_axis_config_version: Arc<SealAxisConfigVersion>,
    pub update_product_type_details: Arc<UpdateProductTypeDetails>,
}

#[derive(Clone)]
pub struct ProductTypeReaderState {
    pub get_axis_config_version: Arc<GetAxisConfigVersion>,
    pub get_current_axis_config_version: Arc<GetCurrentAxisConfigVersion>,
    pub list_axis_config_versions: Arc<ListAxisConfigVersions>,
    pub list_product_types: Arc<ListProductTypes>,
}

impl ProductTypeState {
    pub fn new(
        repository: Arc<dyn ProductTypeRepository>,
        attribute_catalog: Arc<dyn AttributeCatalog>,
        axis_config_repository: Arc<dyn AxisConfigRepository>,
    ) -> Self {
        Self {
            activate_product_type: Arc::new(ActivateProductType::new(Arc::clone(&repository))),
            add_axis_to_axis_config: Arc::new(AddAxisToAxisConfig::new(
                Arc::clone(&repository),
                Arc::clone(&axis_config_repository),
                Arc::clone(&attribute_catalog),
            )),
            archive_product_type: Arc::new(ArchiveProductType::new(Arc::clone(&repository))),
            attach_attribute_to_product_type: Arc::new(AttachAttributeToProductType::new(
                Arc::clone(&repository),
                Arc::clone(&attribute_catalog),
            )),
            create_axis_config_draft: Arc::new(CreateAxisConfigDraft::new(
                Arc::clone(&repository),
                Arc::clone(&axis_config_repository),
            )),
            create_product_type: Arc::new(CreateProductType::new(Arc::clone(&repository))),
            detach_attribute_from_product_type: Arc::new(DetachAttributeFromProductType::new(
                Arc::clone(&repository),
            )),
            get_product_type_by_code: Arc::new(GetProductTypeByCode::new(Arc::clone(&repository))),
            get_product_type_by_id: Arc::new(GetProductTypeById::new(Arc::clone(&repository))),
            list_product_type_attributes: Arc::new(ListProductTypeAttributes::new(
                Arc::clone(&repository),
                attribute_catalog,
            )),
            remove_axis_from_axis_config: Arc::new(RemoveAxisFromAxisConfig::new(
                Arc::clone(&repository),
                Arc::clone(&axis_config_repository),
            )),
            seal_axis_config_version: Arc::new(SealAxisConfigVersion::new(
                Arc::clone(&repository),
                axis_config_repository,
            )),
            update_product_type_details: Arc::new(UpdateProductTypeDetails::new(repository)),
        }
    }
}

impl ProductTypeReaderState {
    pub fn new(repository: Arc<dyn ProductTypeReadRepository>) -> Self {
        Self {
            get_axis_config_version: Arc::new(GetAxisConfigVersion::new(Arc::clone(&repository))),
            get_current_axis_config_version: Arc::new(GetCurrentAxisConfigVersion::new(
                Arc::clone(&repository),
            )),
            list_axis_config_versions: Arc::new(ListAxisConfigVersions::new(Arc::clone(
                &repository,
            ))),
            list_product_types: Arc::new(ListProductTypes::new(repository)),
        }
    }
}

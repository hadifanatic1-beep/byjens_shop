use std::sync::Arc;

use crate::features::attribute::application::{
    ports::{AttributeReadRepository, AttributeRepository},
    use_cases::{
        activate_attribute::ActivateAttribute, activate_attribute_option::ActivateAttributeOption,
        add_attribute_option::AddAttributeOption, archive_attribute::ArchiveAttribute,
        change_attribute_unit::ChangeAttributeUnit, create_attribute::CreateAttribute,
        deactivate_attribute_option::DeactivateAttributeOption,
        get_attribute_by_code::GetAttributeByCode, get_attribute_by_id::GetAttributeById,
        list_attributes::ListAttributes, reorder_attribute_options::ReorderAttributeOptions,
        update_attribute_details::UpdateAttributeDetails,
        update_attribute_option_details::UpdateAttributeOptionDetails,
    },
};

#[derive(Clone)]
pub struct AttributeState {
    pub activate_attribute: Arc<ActivateAttribute>,
    pub activate_attribute_option: Arc<ActivateAttributeOption>,
    pub add_attribute_option: Arc<AddAttributeOption>,
    pub archive_attribute: Arc<ArchiveAttribute>,
    pub change_attribute_unit: Arc<ChangeAttributeUnit>,
    pub create_attribute: Arc<CreateAttribute>,
    pub deactivate_attribute_option: Arc<DeactivateAttributeOption>,
    pub get_attribute_by_code: Arc<GetAttributeByCode>,
    pub get_attribute_by_id: Arc<GetAttributeById>,
    pub reorder_attribute_options: Arc<ReorderAttributeOptions>,
    pub update_attribute_details: Arc<UpdateAttributeDetails>,
    pub update_attribute_option_details: Arc<UpdateAttributeOptionDetails>,
}

#[derive(Clone)]
pub struct AttributeReaderState {
    pub list_attributes: Arc<ListAttributes>,
}

impl AttributeState {
    pub fn new(repository: Arc<dyn AttributeRepository>) -> Self {
        Self {
            activate_attribute: Arc::new(ActivateAttribute::new(Arc::clone(&repository))),
            activate_attribute_option: Arc::new(ActivateAttributeOption::new(Arc::clone(
                &repository,
            ))),
            add_attribute_option: Arc::new(AddAttributeOption::new(Arc::clone(&repository))),
            archive_attribute: Arc::new(ArchiveAttribute::new(Arc::clone(&repository))),
            change_attribute_unit: Arc::new(ChangeAttributeUnit::new(Arc::clone(&repository))),
            create_attribute: Arc::new(CreateAttribute::new(Arc::clone(&repository))),
            deactivate_attribute_option: Arc::new(DeactivateAttributeOption::new(Arc::clone(
                &repository,
            ))),
            get_attribute_by_code: Arc::new(GetAttributeByCode::new(Arc::clone(&repository))),
            get_attribute_by_id: Arc::new(GetAttributeById::new(Arc::clone(&repository))),
            reorder_attribute_options: Arc::new(ReorderAttributeOptions::new(Arc::clone(
                &repository,
            ))),
            update_attribute_details: Arc::new(UpdateAttributeDetails::new(Arc::clone(
                &repository,
            ))),
            update_attribute_option_details: Arc::new(UpdateAttributeOptionDetails::new(
                Arc::clone(&repository),
            )),
        }
    }
}

impl AttributeReaderState {
    pub fn new(repository: Arc<dyn AttributeReadRepository>) -> Self {
        Self {
            list_attributes: Arc::new(ListAttributes::new(repository)),
        }
    }
}

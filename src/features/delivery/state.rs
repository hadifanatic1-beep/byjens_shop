use std::sync::Arc;

use crate::features::delivery::application::{
    CreateDeliveryAddress, CreateDeliveryCoverageRule, CreateDeliveryMethod, DeleteDeliveryAddress,
    DeliveryAddressRepository, DeliveryCatalogRepository, GetDeliveryAddress, GetDeliveryQuotes,
    ListDeliveryAddresses, SetDefaultDeliveryAddress, UpdateDeliveryAddress,
};

#[derive(Clone)]
pub struct DeliveryState {
    pub create_address: Arc<CreateDeliveryAddress>,
    pub delete_address: Arc<DeleteDeliveryAddress>,
    pub get_address: Arc<GetDeliveryAddress>,
    pub list_addresses: Arc<ListDeliveryAddresses>,
    pub set_default_address: Arc<SetDefaultDeliveryAddress>,
    pub update_address: Arc<UpdateDeliveryAddress>,
    pub create_method: Arc<CreateDeliveryMethod>,
    pub create_coverage_rule: Arc<CreateDeliveryCoverageRule>,
    pub get_quotes: Arc<GetDeliveryQuotes>,
}

impl DeliveryState {
    pub fn new(
        address_repository: Arc<dyn DeliveryAddressRepository>,
        catalog_repository: Arc<dyn DeliveryCatalogRepository>,
    ) -> Self {
        Self {
            create_address: Arc::new(CreateDeliveryAddress::new(Arc::clone(&address_repository))),
            delete_address: Arc::new(DeleteDeliveryAddress::new(Arc::clone(&address_repository))),
            get_address: Arc::new(GetDeliveryAddress::new(Arc::clone(&address_repository))),
            list_addresses: Arc::new(ListDeliveryAddresses::new(Arc::clone(&address_repository))),
            set_default_address: Arc::new(SetDefaultDeliveryAddress::new(Arc::clone(
                &address_repository,
            ))),
            update_address: Arc::new(UpdateDeliveryAddress::new(address_repository)),
            create_method: Arc::new(CreateDeliveryMethod::new(Arc::clone(&catalog_repository))),
            create_coverage_rule: Arc::new(CreateDeliveryCoverageRule::new(Arc::clone(
                &catalog_repository,
            ))),
            get_quotes: Arc::new(GetDeliveryQuotes::new(catalog_repository)),
        }
    }
}

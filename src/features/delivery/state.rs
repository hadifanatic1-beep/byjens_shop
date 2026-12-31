use std::sync::Arc;

use crate::features::delivery::application::{
    CreateDeliveryAddress, DeleteDeliveryAddress, DeliveryAddressRepository,
    GetDeliveryAddress, ListDeliveryAddresses, SetDefaultDeliveryAddress, UpdateDeliveryAddress,
};

#[derive(Clone)]
pub struct DeliveryState {
    pub create_address: Arc<CreateDeliveryAddress>,
    pub delete_address: Arc<DeleteDeliveryAddress>,
    pub get_address: Arc<GetDeliveryAddress>,
    pub list_addresses: Arc<ListDeliveryAddresses>,
    pub set_default_address: Arc<SetDefaultDeliveryAddress>,
    pub update_address: Arc<UpdateDeliveryAddress>,
}

impl DeliveryState {
    pub fn new(repository: Arc<dyn DeliveryAddressRepository>) -> Self {
        Self {
            create_address: Arc::new(CreateDeliveryAddress::new(Arc::clone(&repository))),
            delete_address: Arc::new(DeleteDeliveryAddress::new(Arc::clone(&repository))),
            get_address: Arc::new(GetDeliveryAddress::new(Arc::clone(&repository))),
            list_addresses: Arc::new(ListDeliveryAddresses::new(Arc::clone(&repository))),
            set_default_address: Arc::new(SetDefaultDeliveryAddress::new(Arc::clone(&repository))),
            update_address: Arc::new(UpdateDeliveryAddress::new(repository)),
        }
    }
}

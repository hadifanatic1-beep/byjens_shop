mod address_book;

pub use address_book::{
    CreateDeliveryAddress, CreateDeliveryAddressCommand, CreateDeliveryAddressError,
    DeleteDeliveryAddress, DeleteDeliveryAddressError,
    GetDeliveryAddress, GetDeliveryAddressError,
    ListDeliveryAddresses, ListDeliveryAddressesError,
    SetDefaultDeliveryAddress, SetDefaultDeliveryAddressError,
    UpdateDeliveryAddress, UpdateDeliveryAddressCommand, UpdateDeliveryAddressError,
};

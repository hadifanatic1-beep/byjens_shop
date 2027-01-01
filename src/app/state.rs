use crate::{
    features::{
        attribute::state::{AttributeReaderState, AttributeState},
        auth::state::AuthState,
        category::state::CategoryState,
        delivery::state::DeliveryState,
        inventory::state::{InventoryReaderState, InventoryWriterState},
        order::state::OrderState,
        product::state::ProductState,
        product_type::state::{ProductTypeReaderState, ProductTypeState},
    },
    shared::database::DbPool,
};

/// Feature-specific states composed at the application boundary.
pub struct AppFeatureStates {
    pub auth: AuthState,
    pub delivery: DeliveryState,
    pub category: CategoryState,
    pub attribute: AttributeState,
    pub attribute_reader: AttributeReaderState,
    pub product: ProductState,
    pub product_type: ProductTypeState,
    pub product_type_reader: ProductTypeReaderState,
    pub inventory_reader: InventoryReaderState,
    pub inventory_writer: InventoryWriterState,
    pub order: Option<OrderState>,
}

macro_rules! impl_app_state_extractor {
    ($source:ty => $target:ty, $field:ident) => {
        impl axum::extract::FromRef<$source> for $target {
            fn from_ref(state: &$source) -> Self {
                state.$field.clone()
            }
        }
    };
}

#[derive(Clone)]
pub struct AppState {
    pub auth: AuthState,
    pub delivery: DeliveryState,
    pub category: CategoryState,
    pub attribute: AttributeState,
    pub attribute_reader: AttributeReaderState,
    pub product: ProductState,
    pub product_type: ProductTypeState,
    pub product_type_reader: ProductTypeReaderState,
    pub inventory_reader: InventoryReaderState,
    pub inventory_writer: InventoryWriterState,
    pub order: Option<OrderState>,
    pub admin_api_key: Option<String>,
    pub db_pool: Option<DbPool>,
    pub request_timeout_secs: u64,
    pub cors_allowed_origins: Vec<String>,
}

pub struct AppStateOptions {
    pub admin_api_key: Option<String>,
    pub db_pool: Option<DbPool>,
    pub request_timeout_secs: u64,
    pub cors_allowed_origins: Vec<String>,
}

impl AppState {
    pub fn new(features: AppFeatureStates, options: AppStateOptions) -> Self {
        Self {
            auth: features.auth,
            delivery: features.delivery,
            category: features.category,
            attribute: features.attribute,
            attribute_reader: features.attribute_reader,
            product: features.product,
            product_type: features.product_type,
            product_type_reader: features.product_type_reader,
            inventory_reader: features.inventory_reader,
            inventory_writer: features.inventory_writer,
            order: features.order,
            admin_api_key: options.admin_api_key,
            db_pool: options.db_pool,
            request_timeout_secs: options.request_timeout_secs,
            cors_allowed_origins: options.cors_allowed_origins,
        }
    }
}

impl_app_state_extractor!(AppState => CategoryState, category);
impl_app_state_extractor!(AppState => AttributeState, attribute);
impl_app_state_extractor!(AppState => AttributeReaderState, attribute_reader);
impl_app_state_extractor!(AppState => ProductState, product);
impl_app_state_extractor!(AppState => ProductTypeState, product_type);
impl_app_state_extractor!(AppState => ProductTypeReaderState, product_type_reader);
impl_app_state_extractor!(AppState => InventoryReaderState, inventory_reader);
impl_app_state_extractor!(AppState => InventoryWriterState, inventory_writer);
impl_app_state_extractor!(AppState => Option<OrderState>, order);

impl_app_state_extractor!(AppState => DeliveryState, delivery);
impl_app_state_extractor!(AppState => AuthState, auth);

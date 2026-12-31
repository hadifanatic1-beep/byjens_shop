use crate::{
    features::{
        attribute::state::{AttributeReaderState, AttributeState},
        category::state::CategoryState,
        inventory::state::InventoryReaderState,
        product::state::ProductState,
        product_type::state::{ProductTypeReaderState, ProductTypeState},
    },
    shared::database::DbPool,
};

/// Feature-specific states composed at the application boundary.
pub struct AppFeatureStates {
    pub category: CategoryState,
    pub attribute: AttributeState,
    pub attribute_reader: AttributeReaderState,
    pub product: ProductState,
    pub product_type: ProductTypeState,
    pub product_type_reader: ProductTypeReaderState,
    pub inventory_reader: InventoryReaderState,
}

/// Implements `FromRef<AppState>` for a feature state by cloning the
/// corresponding field out of the shared state.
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
    pub category: CategoryState,
    pub attribute: AttributeState,
    pub attribute_reader: AttributeReaderState,
    pub product: ProductState,
    pub product_type: ProductTypeState,
    pub product_type_reader: ProductTypeReaderState,
    pub inventory_reader: InventoryReaderState,
    /// When set, mutating requests must present this as
    /// `Authorization: Bearer <key>` (or `x-api-key: <key>`).
    pub admin_api_key: Option<String>,
    /// Kept for the `/ready` probe. `None` in tests that build the router
    /// without a database.
    pub db_pool: Option<DbPool>,
    pub request_timeout_secs: u64,
    pub cors_allowed_origins: Vec<String>,
}

/// Runtime options that are not part of the feature states: auth, the
/// readiness pool, and HTTP server tuning.
pub struct AppStateOptions {
    pub admin_api_key: Option<String>,
    /// Kept for the `/ready` probe. `None` in tests that build the router
    /// without a database.
    pub db_pool: Option<DbPool>,
    pub request_timeout_secs: u64,
    pub cors_allowed_origins: Vec<String>,
}

impl AppState {
    pub fn new(features: AppFeatureStates, options: AppStateOptions) -> Self {
        Self {
            category: features.category,
            attribute: features.attribute,
            attribute_reader: features.attribute_reader,
            product: features.product,
            product_type: features.product_type,
            product_type_reader: features.product_type_reader,
            inventory_reader: features.inventory_reader,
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

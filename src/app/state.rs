use crate::{
    features::{
        attribute::state::{AttributeReaderState, AttributeState},
        category::state::CategoryState,
        product::state::ProductState,
    },
    impl_app_state_extractor,
    shared::database::DbPool,
};

#[derive(Clone)]
pub struct AppState {
    pub category: CategoryState,
    pub attribute: AttributeState,
    pub attribute_reader: AttributeReaderState,
    pub product: ProductState,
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
/// readiness pool, and HTTP server tuning. Grouped so `AppState::new`
/// stays readable as the options grow.
pub struct AppStateOptions {
    pub admin_api_key: Option<String>,
    /// Kept for the `/ready` probe. `None` in tests that build the router
    /// without a database.
    pub db_pool: Option<DbPool>,
    pub request_timeout_secs: u64,
    pub cors_allowed_origins: Vec<String>,
}

impl AppState {
    pub fn new(
        category: CategoryState,
        attribute: AttributeState,
        attribute_reader: AttributeReaderState,
        product: ProductState,
        options: AppStateOptions,
    ) -> Self {
        Self {
            category,
            attribute,
            attribute_reader,
            product,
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

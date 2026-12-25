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

impl AppState {
    pub fn new(
        category: CategoryState,
        attribute: AttributeState,
        attribute_reader: AttributeReaderState,
        product: ProductState,
        admin_api_key: Option<String>,
        db_pool: Option<DbPool>,
        request_timeout_secs: u64,
        cors_allowed_origins: Vec<String>,
    ) -> Self {
        Self {
            category,
            attribute,
            attribute_reader,
            product,
            admin_api_key,
            db_pool,
            request_timeout_secs,
            cors_allowed_origins,
        }
    }
}

impl_app_state_extractor!(AppState => CategoryState, category);
impl_app_state_extractor!(AppState => AttributeState, attribute);
impl_app_state_extractor!(AppState => AttributeReaderState, attribute_reader);
impl_app_state_extractor!(AppState => ProductState, product);

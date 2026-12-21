use crate::features::{
    attribute::state::{AttributeReaderState, AttributeState},
    category::state::CategoryState,
    product::state::ProductState,
};
use crate::impl_app_state_extractor;

#[derive(Clone)]
pub struct AppState {
    pub category: CategoryState,
    pub attribute: AttributeState,
    pub attribute_reader: AttributeReaderState,
    pub product: ProductState,
}

impl AppState {
    pub fn new(
        category: CategoryState,
        attribute: AttributeState,
        attribute_reader: AttributeReaderState,
        product: ProductState,
    ) -> Self {
        Self {
            category,
            attribute,
            attribute_reader,
            product,
        }
    }
}

impl_app_state_extractor!(AppState => CategoryState, category);
impl_app_state_extractor!(AppState => AttributeState, attribute);
impl_app_state_extractor!(AppState => AttributeReaderState, attribute_reader);
impl_app_state_extractor!(AppState => ProductState, product);

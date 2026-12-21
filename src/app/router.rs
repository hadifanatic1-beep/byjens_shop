use axum::Router;
use tower_http::trace::TraceLayer;

use crate::{
    app::AppState,
    features::{
        attribute::presentation::http::route::attribute_routes,
        category::presentation::http::route::category_routes,
        product::presentation::http::route::product_routes,
    },
};

pub fn app_router(state: AppState) -> Router {
    Router::new()
        .nest("/categories", category_routes())
        .nest("/attributes", attribute_routes())
        .nest("/products", product_routes())
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

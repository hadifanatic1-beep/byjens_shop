use axum::{Router, routing::get};

use crate::{
    app::AppState,
    features::inventory::presentation::http::handlers::list_stock_movement_history::list_stock_movement_history,
};

pub fn inventory_routes() -> Router<AppState> {
    Router::new().route(
        "/items/{inventory_item_id}/warehouses/{warehouse_id}/movements",
        get(list_stock_movement_history),
    )
}

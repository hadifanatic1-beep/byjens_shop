use axum::{Router, routing::get};

use crate::{
    app::AppState,
    features::inventory::presentation::http::handlers::{
        get_stock_movement::get_stock_movement,
        list_stock_movement_history::list_stock_movement_history,
    },
};

pub fn inventory_routes() -> Router<AppState> {
    Router::new()
        .route(
            "/items/{inventory_item_id}/warehouses/{warehouse_id}/movements",
            get(list_stock_movement_history),
        )
        .route(
            "/items/{inventory_item_id}/warehouses/{warehouse_id}/movements/{movement_id}",
            get(get_stock_movement),
        )
}

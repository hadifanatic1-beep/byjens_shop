use axum::{
    Router,
    routing::{get, post},
};

use crate::{
    app::AppState,
    features::inventory::presentation::http::handlers::{
        expire_due_reservations::expire_due_reservations, get_stock_movement::get_stock_movement,
        get_stock_reservation::get_stock_reservation,
        list_stock_movement_history::list_stock_movement_history,
        list_stock_reservation_events::list_stock_reservation_events,
        list_stock_reservations::list_stock_reservations,
        list_stock_reservations_by_reference::list_stock_reservations_by_reference,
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
        .route("/reservations", get(list_stock_reservations))
        .route(
            "/reservations/references/{reference_type}/{reference_id}",
            get(list_stock_reservations_by_reference),
        )
        .route("/reservations/expire-due", post(expire_due_reservations))
        .route("/reservations/{reservation_id}", get(get_stock_reservation))
        .route(
            "/reservations/{reservation_id}/events",
            get(list_stock_reservation_events),
        )
}

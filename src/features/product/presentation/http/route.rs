use axum::{
    Router,
    routing::{get, post, put},
};

use crate::{
    app::AppState,
    features::product::presentation::http::handlers::{
        create_product, delete_product, get_product_by_id, get_product_by_slug, list_products,
        remove_product_attribute_value, set_product_attribute_value, update_product_details,
    },
};

pub fn product_routes() -> Router<AppState> {
    Router::new()
        .route("/", post(create_product).get(list_products))
        .route("/slug/{slug}", get(get_product_by_slug))
        .route(
            "/{id}",
            get(get_product_by_id)
                .patch(update_product_details)
                .delete(delete_product),
        )
        .route(
            "/{id}/attributes/{attribute_id}",
            put(set_product_attribute_value).delete(remove_product_attribute_value),
        )
}

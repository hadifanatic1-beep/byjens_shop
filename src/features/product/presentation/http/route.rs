use axum::{
    Router,
    routing::{get, patch, post, put},
};

use crate::{
    app::AppState,
    features::product::presentation::http::handlers::{
        create_product, create_product_variant, delete_product, delete_product_variant,
        get_product_by_id, get_product_by_slug, get_product_variant, list_product_variants,
        list_products, remove_product_attribute_value, set_product_attribute_value,
        update_product_details, update_product_variant,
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
        .route(
            "/{id}/variants",
            post(create_product_variant).get(list_product_variants),
        )
        .route(
            "/{id}/variants/{variant_id}",
            get(get_product_variant)
                .patch(update_product_variant)
                .delete(delete_product_variant),
        )
}

use axum::{
    Router,
    routing::{delete, get, patch, post},
};

use crate::{
    app::AppState,
    features::product_type::presentation::http::handlers::{
        activate_product_type::activate_product_type,
        archive_product_type::archive_product_type,
        attach_attribute_to_product_type::attach_attribute_to_product_type,
        create_product_type::create_product_type,
        detach_attribute_from_product_type::detach_attribute_from_product_type,
        get_product_type_by_code::get_product_type_by_code,
        get_product_type_by_id::get_product_type_by_id,
        list_product_type_attributes::list_product_type_attributes,
        list_product_types::list_product_types,
        update_product_type_details::update_product_type_details,
    },
};

pub fn product_type_routes() -> Router<AppState> {
    Router::new()
        .route("/", post(create_product_type).get(list_product_types))
        .route("/code/{code}", get(get_product_type_by_code))
        .route(
            "/{id}",
            get(get_product_type_by_id).patch(update_product_type_details),
        )
        .route("/{id}/activate", post(activate_product_type))
        .route("/{id}/archive", post(archive_product_type))
        .route("/{id}/attributes", get(list_product_type_attributes))
        .route(
            "/{id}/attributes/{attribute_id}",
            post(attach_attribute_to_product_type)
                .delete(detach_attribute_from_product_type),
        )
}

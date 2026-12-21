use axum::{
    Router,
    routing::{get, patch, post},
};

use crate::{
    app::AppState,
    features::attribute::presentation::http::handlers::{
        activate_attribute::activate_attribute,
        activate_attribute_option::activate_attribute_option,
        add_attribute_option::add_attribute_option, archive_attribute::archive_attribute,
        change_attribute_unit::change_attribute_unit, create_attribute::create_attribute,
        deactivate_attribute_option::deactivate_attribute_option,
        get_attribute_by_code::get_attribute_by_code, get_attribute_by_id::get_attribute_by_id,
        list_attributes::list_attributes, reorder_attribute_options::reorder_attribute_options,
        update_attribute_details::update_attribute_details,
        update_attribute_option_details::update_attribute_option_details,
    },
};

pub fn attribute_routes() -> Router<AppState> {
    Router::new()
        .route("/", post(create_attribute).get(list_attributes))
        .route("/code/{code}", get(get_attribute_by_code))
        .route(
            "/{id}",
            get(get_attribute_by_id).patch(update_attribute_details),
        )
        .route("/{id}/unit", patch(change_attribute_unit))
        .route("/{id}/activate", post(activate_attribute))
        .route("/{id}/archive", post(archive_attribute))
        .route("/{id}/options", post(add_attribute_option))
        .route(
            "/{id}/options/{option_id}",
            patch(update_attribute_option_details),
        )
        .route(
            "/{id}/options/{option_id}/activate",
            post(activate_attribute_option),
        )
        .route(
            "/{id}/options/{option_id}/deactivate",
            post(deactivate_attribute_option),
        )
        .route(
            "/{id}/options/{option_id}/sort",
            patch(reorder_attribute_options),
        )
}

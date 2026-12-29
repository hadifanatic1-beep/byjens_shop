use axum::{
    Router,
    routing::{delete, get, post},
};

use crate::{
    app::AppState,
    features::product_type::presentation::http::handlers::{
        activate_product_type::activate_product_type,
        add_axis_to_axis_config::add_axis_to_axis_config,
        archive_product_type::archive_product_type,
        attach_attribute_to_product_type::attach_attribute_to_product_type,
        create_axis_config_draft::create_axis_config_draft,
        create_product_type::create_product_type,
        detach_attribute_from_product_type::detach_attribute_from_product_type,
        get_axis_config_version::get_axis_config_version,
        get_current_axis_config_version::get_current_axis_config_version,
        get_product_type_by_code::get_product_type_by_code,
        get_product_type_by_id::get_product_type_by_id,
        list_axis_config_versions::list_axis_config_versions,
        list_product_type_attributes::list_product_type_attributes,
        list_product_types::list_product_types,
        remove_axis_from_axis_config::remove_axis_from_axis_config,
        seal_axis_config_version::seal_axis_config_version,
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
            post(attach_attribute_to_product_type).delete(detach_attribute_from_product_type),
        )
        .route(
            "/{id}/axis-config/draft",
            post(create_axis_config_draft),
        )
        .route(
            "/{id}/axis-config/current",
            get(get_current_axis_config_version),
        )
        .route(
            "/{id}/axis-config/versions",
            get(list_axis_config_versions),
        )
        .route(
            "/{id}/axis-config/versions/{version_id}",
            get(get_axis_config_version),
        )
        .route(
            "/{id}/axis-config/versions/{version_id}/axes",
            post(add_axis_to_axis_config),
        )
        .route(
            "/{id}/axis-config/versions/{version_id}/axes/{attribute_id}",
            delete(remove_axis_from_axis_config),
        )
        .route(
            "/{id}/axis-config/versions/{version_id}/seal",
            post(seal_axis_config_version),
        )
}

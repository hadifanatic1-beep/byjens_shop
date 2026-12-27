use axum::{
    Router,
    routing::{delete, get, patch, post, put},
};

use crate::{
    app::AppState,
    features::category::presentation::http::handlers::{
        create_category::create_category, delete_category::delete_category,
        get_category_attributes::get_category_attributes, get_category_by_id::get_category_by_id,
        get_category_by_slug::get_category_by_slug, get_category_children::get_category_children,
        get_category_subtree::get_category_subtree, get_category_tree::get_category_tree,
        get_root_categories::get_root_categories, move_category_to_parent::move_category_to_parent,
        remove_category_filter::remove_category_filter, reorder_category::reorder_category,
        seed_category_filters_from_product_type::seed_category_filters_from_product_type,
        set_category_filters::set_category_filters,
        update_category_details::update_category_details,
    },
};

pub fn category_routes() -> Router<AppState> {
    Router::new()
        .route("/", post(create_category))
        .route("/root", get(get_root_categories))
        .route("/tree", get(get_category_tree))
        .route("/slug/{slug}", get(get_category_by_slug))
        .route(
            "/{id}",
            get(get_category_by_id)
                .delete(delete_category)
                .patch(update_category_details),
        )
        .route("/{id}/move", patch(move_category_to_parent))
        .route("/{id}/sort", patch(reorder_category))
        .route(
            "/{id}/attributes",
            get(get_category_attributes).put(set_category_filters),
        )
        .route(
            "/{id}/attributes/seed-from-product-type",
            post(seed_category_filters_from_product_type),
        )
        .route(
            "/{id}/attributes/{attribute_id}",
            delete(remove_category_filter),
        )
        .route("/{id}/children", get(get_category_children))
        .route("/{id}/subtree", get(get_category_subtree))
}

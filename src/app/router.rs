use std::time::Duration;

use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Request, State},
    http::{
        HeaderValue, Method, StatusCode,
        header::{AUTHORIZATION, CONTENT_TYPE},
    },
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::get,
};
use diesel_async::RunQueryDsl;
use tower_http::{
    cors::{AllowOrigin, CorsLayer},
    timeout::TimeoutLayer,
    trace::TraceLayer,
};

use crate::{
    app::AppState,
    features::{
        attribute::presentation::http::route::attribute_routes,
        category::presentation::http::route::category_routes,
        product::presentation::http::route::product_routes,
        product_type::presentation::http::route::product_type_routes,
    },
    shared::http::error::ApiError,
};

const MAX_BODY_BYTES: usize = 1_048_576;

pub fn app_router(state: AppState) -> Router {
    let auth_state = state.clone();
    let timeout_secs = state.request_timeout_secs;
    let cors_allowed_origins = state.cors_allowed_origins.clone();

    let mut router = Router::new()
        .route("/health", get(health))
        .route("/ready", get(ready))
        .nest("/categories", category_routes())
        .nest("/attributes", attribute_routes())
        .nest("/products", product_routes())
        .nest("/product-types", product_type_routes())
        .layer(DefaultBodyLimit::max(MAX_BODY_BYTES))
        .layer(TimeoutLayer::with_status_code(
            StatusCode::REQUEST_TIMEOUT,
            Duration::from_secs(timeout_secs.max(1)),
        ))
        .layer(middleware::from_fn_with_state(
            auth_state,
            require_admin_for_writes,
        ))
        .layer(TraceLayer::new_for_http());

    if !cors_allowed_origins.is_empty() {
        let origins: Vec<HeaderValue> = cors_allowed_origins
            .iter()
            .filter_map(|origin| HeaderValue::from_str(origin).ok())
            .collect();

        if !origins.is_empty() {
            router = router.layer(
                CorsLayer::new()
                    .allow_origin(AllowOrigin::list(origins))
                    .allow_methods([
                        Method::GET,
                        Method::POST,
                        Method::PUT,
                        Method::PATCH,
                        Method::DELETE,
                        Method::OPTIONS,
                    ])
                    .allow_headers([AUTHORIZATION, CONTENT_TYPE]),
            );
        }
    }

    router.with_state(state)
}

async fn health() -> Json<serde_json::Value> {
    Json(serde_json::json!({ "status": "ok" }))
}

async fn ready(State(state): State<AppState>) -> Response {
    let not_ready = || {
        ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "NOT_READY",
            "Database is not ready",
        )
        .into_response()
    };

    let Some(pool) = &state.db_pool else {
        return not_ready();
    };

    let mut connection = match pool.get().await {
        Ok(connection) => connection,
        Err(error) => {
            tracing::warn!("Readiness check pool checkout failed: {error}");
            return not_ready();
        }
    };

    match diesel::sql_query("SELECT 1").execute(&mut connection).await {
        Ok(_) => Json(serde_json::json!({ "status": "ready" })).into_response(),
        Err(error) => {
            tracing::warn!("Readiness check query failed: {error}");
            not_ready()
        }
    }
}

/// Rejects mutating requests without a valid admin API key whenever
/// `ADMIN_API_KEY` is configured. Read requests stay public either way.
/// A missing key reaches this layer only in explicit local-development
/// unauthenticated mode: `Config::load` fails closed in production and
/// in development without the bypass opt-in (see `app::config`).
async fn require_admin_for_writes(
    State(state): State<AppState>,
    request: Request,
    next: Next,
) -> Response {
    let is_write = matches!(
        request.method(),
        &Method::POST | &Method::PUT | &Method::PATCH | &Method::DELETE
    );

    if !is_write {
        return next.run(request).await;
    }

    let Some(expected) = &state.admin_api_key else {
        return next.run(request).await;
    };

    let provided = request
        .headers()
        .get(AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| {
            let (scheme, token) = value.split_once(' ')?;
            scheme.eq_ignore_ascii_case("Bearer").then(|| token.trim())
        })
        .or_else(|| {
            request
                .headers()
                .get("x-api-key")
                .and_then(|value| value.to_str().ok())
        });

    match provided {
        Some(candidate) if constant_time_eq(candidate, expected) => next.run(request).await,
        _ => ApiError::new(
            StatusCode::UNAUTHORIZED,
            "UNAUTHORIZED",
            "A valid admin API key is required for this operation",
        )
        .into_response(),
    }
}

fn constant_time_eq(left: &str, right: &str) -> bool {
    let (left, right) = (left.as_bytes(), right.as_bytes());
    let mut diff: u8 = u8::from(left.len() != right.len());

    for index in 0..left.len().max(right.len()) {
        diff |= left.get(index).copied().unwrap_or(0) ^ right.get(index).copied().unwrap_or(0);
    }

    diff == 0
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use axum::{
        body::Body,
        http::{Request, StatusCode},
    };
    use tower::ServiceExt as _;

    use super::*;
    use crate::features::{
        attribute::{
            application::MockAttributeRepository,
            infrastructure::PostgresAttributeReadRepository,
            state::{AttributeReaderState, AttributeState},
        },
        category::{
            application::{
                MockAttributeCatalog as MockCategoryAttributeCatalog, MockCategoryFilterRepository,
                MockCategoryRepository, MockProductTypeCatalog as MockCategoryProductTypeCatalog,
            },
            state::CategoryState,
        },
        product::{
            application::{
                MockProductRepository, MockProductTypeCatalog, MockProductVariantRepository,
                ports::MockAttributeCatalog,
            },
            state::ProductState,
        },
        product_type::{
            application::ports::{
                MockAttributeCatalog as MockProductTypeAttributeCatalog,
                MockProductTypeReadRepository, MockProductTypeRepository,
            },
            state::{ProductTypeReaderState, ProductTypeState},
        },
    };

    fn test_state(admin_api_key: Option<String>) -> AppState {
        // The read repository is never called by these tests (they only
        // exercise `/health` and the auth short-circuit, which runs before
        // any handler). A pool over an unreachable URL is therefore enough
        // to build the state; no connection is opened.
        let pool =
            crate::shared::database::create_pool("postgres://unused:unused@127.0.0.1:1/unused")
                .expect("pool builds without connecting");

        AppState::new(
            CategoryState::new(
                Arc::new(MockCategoryRepository::new()),
                Arc::new(MockCategoryFilterRepository::new()),
                Arc::new(MockCategoryProductTypeCatalog::new()),
                Arc::new(MockCategoryAttributeCatalog::new()),
            ),
            AttributeState::new(Arc::new(MockAttributeRepository::new())),
            AttributeReaderState::new(Arc::new(PostgresAttributeReadRepository::new(pool))),
            ProductState::new(
                Arc::new(MockProductRepository::new()),
                Arc::new(MockProductVariantRepository::new()),
                Arc::new(MockAttributeCatalog::new()),
                Arc::new(MockProductTypeCatalog::new()),
            ),
            ProductTypeState::new(
                Arc::new(MockProductTypeRepository::new()),
                Arc::new(MockProductTypeAttributeCatalog::new()),
            ),
            ProductTypeReaderState::new(Arc::new(MockProductTypeReadRepository::new())),
            crate::app::AppStateOptions {
                admin_api_key,
                db_pool: None,
                request_timeout_secs: 30,
                cors_allowed_origins: Vec::new(),
            },
        )
    }

    #[tokio::test]
    async fn health_is_public_and_ok() {
        let app = app_router(test_state(Some("secret-key".to_owned())));

        let response = app
            .oneshot(Request::get("/health").body(Body::empty()).unwrap())
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn write_without_api_key_is_rejected() {
        let app = app_router(test_state(Some("secret-key".to_owned())));

        let response = app
            .oneshot(
                Request::post("/products")
                    .header("content-type", "application/json")
                    .body(Body::from("{}"))
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn write_with_api_key_passes_the_auth_gate() {
        let app = app_router(test_state(Some("secret-key".to_owned())));

        // The body is invalid for the handler, so anything but 401 proves
        // the request passed the auth gate and reached validation.
        let response = app
            .oneshot(
                Request::post("/products")
                    .header("content-type", "application/json")
                    .header("authorization", "Bearer secret-key")
                    .body(Body::from("{}"))
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_ne!(response.status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn write_with_wrong_api_key_is_rejected() {
        let app = app_router(test_state(Some("secret-key".to_owned())));

        let response = app
            .oneshot(
                Request::post("/products")
                    .header("content-type", "application/json")
                    .header("authorization", "Bearer wrong-key")
                    .body(Body::from("{}"))
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn write_with_x_api_key_header_passes_the_auth_gate() {
        let app = app_router(test_state(Some("secret-key".to_owned())));

        let response = app
            .oneshot(
                Request::post("/products")
                    .header("content-type", "application/json")
                    .header("x-api-key", "secret-key")
                    .body(Body::from("{}"))
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_ne!(response.status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn write_without_key_passes_only_in_explicit_open_mode() {
        // Router-level contract for the explicit local-development
        // bypass: with no configured key (reachable only through
        // Config's development opt-in) the gate lets writes through.
        let app = app_router(test_state(None));

        let response = app
            .oneshot(
                Request::post("/products")
                    .header("content-type", "application/json")
                    .body(Body::from("{}"))
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_ne!(response.status(), StatusCode::UNAUTHORIZED);
    }
}

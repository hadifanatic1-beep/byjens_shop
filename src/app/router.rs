use std::time::Duration;

use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Request, State},
    http::{
        HeaderName, HeaderValue, Method, StatusCode,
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
        auth::presentation::http::{
            auth_routes,
            session_middleware::SessionAuthenticationState,
        },
        category::presentation::http::route::category_routes,
        inventory::presentation::http::route::inventory_routes,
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
        .nest(
            "/auth",
            auth_routes(
                SessionAuthenticationState::any_audience(state.auth.validate_session()),
                state.cors_allowed_origins.clone(),
            ),
        )
        .nest("/categories", category_routes())
        .nest("/attributes", attribute_routes())
        .nest("/products", product_routes())
        .nest("/product-types", product_type_routes())
        .nest("/inventory", inventory_routes())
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
                    .allow_credentials(true)
                    .allow_methods([
                        Method::GET,
                        Method::POST,
                        Method::PUT,
                        Method::PATCH,
                        Method::DELETE,
                        Method::OPTIONS,
                    ])
                    .allow_headers([
                        AUTHORIZATION,
                        CONTENT_TYPE,
                        // Accepted by the auth middleware as an
                        // alternative to `Authorization: Bearer …`;
                        // browsers must be allowed to send it in
                        // cross-origin preflight requests.
                        HeaderName::from_static("x-api-key"),
                    ]),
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
    let is_public_auth_endpoint = request.method() == Method::POST
        && matches!(
            request.uri().path(),
            "/auth/otp/request"
                | "/auth/otp/verify"
                | "/auth/logout"
                | "/auth/logout-all"
                | "/auth/sessions/revoke-others"
        );
    if is_public_auth_endpoint {
        return next.run(request).await;
    }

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
        auth::state::AuthState,
        category::{
            application::{
                MockAttributeCatalog as MockCategoryAttributeCatalog, MockCategoryFilterRepository,
                MockCategoryRepository, MockProductTypeCatalog as MockCategoryProductTypeCatalog,
            },
            state::CategoryState,
        },
        delivery::{
            application::ports::{MockDeliveryAddressRepository, MockDeliveryCatalogRepository},
            state::DeliveryState,
        },
        inventory::{
            application::ports::{
                MockStockMovementReadRepository, MockStockReservationReadRepository,
                MockStockReservationRepository,
            },
            state::{InventoryReaderState, InventoryWriterState},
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
                MockAttributeCatalog as MockProductTypeAttributeCatalog, MockAxisConfigRepository,
                MockProductTypeReadRepository, MockProductTypeRepository,
            },
            state::{ProductTypeReaderState, ProductTypeState},
        },
    };

    fn test_state(admin_api_key: Option<String>) -> AppState {
        test_state_with_cors(admin_api_key, Vec::new())
    }

    fn test_state_with_cors(
        admin_api_key: Option<String>,
        cors_allowed_origins: Vec<String>,
    ) -> AppState {
        test_state_with_auth_and_cors(AuthState::disabled(), admin_api_key, cors_allowed_origins)
    }

    fn test_state_with_auth_and_cors(
        auth: AuthState,
        admin_api_key: Option<String>,
        cors_allowed_origins: Vec<String>,
    ) -> AppState {
        // The read repository is never called by these tests (they only
        // exercise `/health` and the auth short-circuit, which runs before
        // any handler). A pool over an unreachable URL is therefore enough
        // to build the state; no connection is opened.
        let pool =
            crate::shared::database::create_pool("postgres://unused:unused@127.0.0.1:1/unused")
                .expect("pool builds without connecting");

        AppState::new(
            crate::app::AppFeatureStates {
                auth,
                delivery: DeliveryState::new(
                    Arc::new(MockDeliveryAddressRepository::new()),
                    Arc::new(MockDeliveryCatalogRepository::new()),
                ),
                category: CategoryState::new(
                    Arc::new(MockCategoryRepository::new()),
                    Arc::new(MockCategoryFilterRepository::new()),
                    Arc::new(MockCategoryProductTypeCatalog::new()),
                    Arc::new(MockCategoryAttributeCatalog::new()),
                ),
                attribute: AttributeState::new(Arc::new(MockAttributeRepository::new())),
                attribute_reader: AttributeReaderState::new(Arc::new(
                    PostgresAttributeReadRepository::new(pool),
                )),
                product: ProductState::new(
                    Arc::new(MockProductRepository::new()),
                    Arc::new(MockProductVariantRepository::new()),
                    Arc::new(MockAttributeCatalog::new()),
                    Arc::new(MockProductTypeCatalog::new()),
                ),
                product_type: ProductTypeState::new(
                    Arc::new(MockProductTypeRepository::new()),
                    Arc::new(MockProductTypeAttributeCatalog::new()),
                    Arc::new(MockAxisConfigRepository::new()),
                ),
                product_type_reader: ProductTypeReaderState::new(Arc::new(
                    MockProductTypeReadRepository::new(),
                )),
                inventory_reader: InventoryReaderState::new(
                    Arc::new(MockStockMovementReadRepository::new()),
                    Arc::new(MockStockReservationReadRepository::new()),
                ),
                inventory_writer: InventoryWriterState::new(Arc::new(
                    MockStockReservationRepository::new(),
                )),
                order: None,
            },
            crate::app::AppStateOptions {
                admin_api_key,
                db_pool: None,
                request_timeout_secs: 30,
                cors_allowed_origins,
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
    async fn otp_verify_issues_a_secure_customer_session_cookie() {
        use crate::features::auth::{
            application::{
                CompleteOtpLogin, CreateSession, OtpPolicy, RequestOtp, VerifyOtp,
                ports::{
                    MockOtpChallengeRepository, MockSessionRepository, MockUserRepository,
                    OtpCodeGenerator, OtpDelivery, OtpVerificationResult, UserRepository,
                },
            },
            domain::SessionAudience,
            infrastructure::FakeOtpProvider,
        };
        use chrono::Duration;

        let provider = Arc::new(FakeOtpProvider::new());
        let delivery: Arc<dyn OtpDelivery> = provider.clone();
        let generator: Arc<dyn OtpCodeGenerator> = provider;

        let mut request_repository = MockOtpChallengeRepository::new();
        request_repository
            .expect_is_eligible()
            .returning(|_, _| Ok(false));
        let request_otp = Arc::new(
            RequestOtp::new(
                Arc::new(request_repository),
                delivery.clone(),
                generator.clone(),
                [42_u8; 32],
                OtpPolicy {
                    code_ttl: Duration::minutes(5),
                    resend_cooldown: Duration::seconds(30),
                    max_attempts: 5,
                },
            )
            .expect("valid OTP policy"),
        );

        let mut verify_repository = MockOtpChallengeRepository::new();
        verify_repository
            .expect_verify_and_consume()
            .returning(|_, _, _, _, _, _| Ok(OtpVerificationResult::Verified));
        let verify_otp = Arc::new(
            VerifyOtp::new(Arc::new(verify_repository), [42_u8; 32], 5)
                .expect("valid OTP attempt limit"),
        );

        let expected_user_id = uuid::Uuid::new_v4();
        let mut users = MockUserRepository::new();
        users
            .expect_find_or_create_customer()
            .returning(move |phone, now| {
                Ok(Some(crate::features::auth::application::AuthUser {
                    id: expected_user_id,
                    phone_number: phone.to_owned(),
                    phone_verified_at: Some(now),
                    first_name: None,
                    last_name: None,
                    email: None,
                }))
            });
        let users: Arc<dyn UserRepository> = Arc::new(users);

        let mut sessions = MockSessionRepository::new();
        sessions
            .expect_create()
            .withf(|session| session.audience == SessionAudience::Customer)
            .returning(|_| Ok(()));
        let create_session = Arc::new(
            CreateSession::new(
                Arc::new(sessions),
                Duration::minutes(30),
                Duration::days(30),
            )
            .expect("valid session timeouts"),
        );
        let login = Arc::new(CompleteOtpLogin::new(
            verify_otp,
            Arc::clone(&users),
            create_session,
        ));

        let auth = AuthState::new(delivery, generator)
            .with_user_repository(users)
            .with_otp_use_cases(request_otp, login);
        let app = app_router(test_state_with_auth_and_cors(
            auth,
            Some("legacy-admin-key".to_owned()),
            Vec::new(),
        ));

        let response = app
            .oneshot(
                Request::post("/auth/otp/verify")
                    .header("content-type", "application/json")
                    .header("user-agent", "test-client")
                    .body(Body::from(
                        r#"{ "phone_number": "+14155550123", "purpose": "customer_login", "code": "000000" }"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::OK);
        let cookie = response
            .headers()
            .get("set-cookie")
            .expect("session cookie is issued")
            .to_str()
            .expect("cookie is valid header text");
        assert!(cookie.starts_with("__Host-customer_session="));
        assert!(cookie.contains("Path=/"));
        assert!(cookie.contains("HttpOnly"));
        assert!(cookie.contains("Secure"));
        assert!(cookie.contains("SameSite=Lax"));
        assert!(cookie.contains("Max-Age="));
        assert!(!cookie.contains("Domain="));
        assert_eq!(
            response
                .headers()
                .get("cache-control")
                .and_then(|value| value.to_str().ok()),
            Some("no-store")
        );
    }

    #[tokio::test]
    async fn otp_request_is_public_but_reports_disabled_delivery() {
        let app = app_router(test_state(Some("secret-key".to_owned())));

        let response = app
            .oneshot(
                Request::post("/auth/otp/request")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{ "phone_number": "+14155550123", "purpose": "customer_login" }"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();

        // A 503 proves the public OTP route bypassed the legacy admin API-key
        // gate and reached AuthState, where OTP is deliberately disabled.
        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
    }

    #[tokio::test]
    async fn otp_verify_is_public_but_reports_disabled_delivery() {
        let app = app_router(test_state(Some("secret-key".to_owned())));

        let response = app
            .oneshot(
                Request::post("/auth/otp/verify")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{ "phone_number": "+14155550123", "purpose": "customer_login", "code": "000000" }"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
    }

    #[tokio::test]
    async fn auth_me_rejects_requests_without_a_session_cookie() {
        let app = app_router(test_state(Some("legacy-admin-key".to_owned())));

        let response = app
            .oneshot(Request::get("/auth/me").body(Body::empty()).unwrap())
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn logout_bypasses_legacy_api_key_but_requires_a_valid_origin_and_session() {
        let app = app_router(test_state(Some("legacy-admin-key".to_owned())));

        let response = app
            .oneshot(
                Request::post("/auth/logout")
                    .header("host", "shop.example.com")
                    .header("origin", "https://shop.example.com")
                    .header("cookie", "__Host-customer_session=invalid")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        // The request passed the legacy API-key gate and reached session
        // validation, which reports unavailable in this disabled test state.
        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
    }

    #[tokio::test]
    async fn logout_rejects_missing_origin_before_session_validation() {
        let app = app_router(test_state(Some("legacy-admin-key".to_owned())));

        let response = app
            .oneshot(
                Request::post("/auth/logout")
                    .header("cookie", "__Host-customer_session=invalid")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::FORBIDDEN);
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

    #[tokio::test]
    async fn cors_preflight_permits_x_api_key_header() {
        // Browsers send a preflight before a cross-origin request
        // carrying a non-simple header. The auth middleware accepts
        // `x-api-key`, so the CORS layer must allow it too —
        // otherwise browser clients using that header are blocked
        // before the request ever reaches auth.
        let app = app_router(test_state_with_cors(
            Some("secret-key".to_owned()),
            vec!["https://shop.example".to_owned()],
        ));

        let response = app
            .oneshot(
                Request::options("/products")
                    .header("origin", "https://shop.example")
                    .header("access-control-request-method", "POST")
                    .header("access-control-request-headers", "x-api-key, content-type")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response
                .headers()
                .get("access-control-allow-credentials")
                .and_then(|value| value.to_str().ok()),
            Some("true"),
            "credentialed session cookies must be allowed for configured origins"
        );

        let allow_headers = response
            .headers()
            .get("access-control-allow-headers")
            .expect("preflight advertises allowed headers")
            .to_str()
            .expect("allow-headers is visible ASCII");

        let allow_headers = allow_headers.to_lowercase();
        assert!(
            allow_headers.contains("x-api-key"),
            "x-api-key must be permitted by preflight, got: {allow_headers}"
        );
        assert!(
            allow_headers.contains("authorization"),
            "Bearer auth header must remain permitted, got: {allow_headers}"
        );
    }

    #[tokio::test]
    async fn cors_preflight_rejects_unconfigured_origin() {
        let app = app_router(test_state_with_cors(
            Some("secret-key".to_owned()),
            vec!["https://shop.example".to_owned()],
        ));

        let response = app
            .oneshot(
                Request::options("/products")
                    .header("origin", "https://evil.example")
                    .header("access-control-request-method", "POST")
                    .header("access-control-request-headers", "x-api-key")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert!(
            response
                .headers()
                .get("access-control-allow-origin")
                .is_none(),
            "unconfigured origins must not receive an allow-origin grant"
        );
    }

    #[tokio::test]
    async fn inventory_history_requires_source_type_and_source_id_together() {
        let app = app_router(test_state(None));
        let item_id = uuid::Uuid::new_v4();
        let warehouse_id = uuid::Uuid::new_v4();
        let uri = format!(
            "/inventory/items/{item_id}/warehouses/{warehouse_id}/movements?source_type=supplier_delivery"
        );

        let response = app
            .oneshot(Request::get(uri).body(Body::empty()).unwrap())
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    }
}

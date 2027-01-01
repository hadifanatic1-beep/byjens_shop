use axum::{
    Json, Router,
    extract::{Extension, Request, State},
    http::{
        HeaderMap, HeaderValue, StatusCode, Uri,
        header::{CACHE_CONTROL, HOST, ORIGIN, SET_COOKIE, USER_AGENT},
    },
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use chrono::Utc;
use serde::Deserialize;

use crate::{
    app::AppState,
    features::auth::{
        application::{
            CompleteOtpLoginError, CompleteOtpLoginInput, OtpUseCaseError, RequestOtpInput,
            SessionMetadata,
        },
        domain::{AuthenticatedPrincipal, OtpPurpose, SessionAudience},
        presentation::http::{
            guards::{require_audience, require_authenticated, require_permission},
            session_middleware::{SessionAuthenticationState, authenticate_session},
        },
    },
    shared::http::error::ApiError,
};

pub fn auth_routes(
    session_authentication: SessionAuthenticationState,
    allowed_origins: Vec<String>,
) -> Router<AppState> {
    let admin_routes = Router::new()
        .route("/admin/me", get(current_session))
        .route(
            "/admin/access-control",
            get(current_session).route_layer(middleware::from_fn_with_state(
                "access_control.manage".to_owned(),
                require_permission,
            )),
        )
        .route_layer(middleware::from_fn_with_state(
            SessionAudience::Admin,
            require_audience,
        ));

    let session_routes = Router::new()
        .route("/me", get(current_session))
        .route("/logout", post(logout))
        .route("/logout-all", post(logout_all))
        .route("/sessions", get(list_sessions))
        .route("/sessions/revoke-others", post(revoke_other_sessions))
        .merge(admin_routes)
        .route_layer(middleware::from_fn(require_authenticated))
        .route_layer(middleware::from_fn_with_state(
            session_authentication,
            authenticate_session,
        ))
        .route_layer(middleware::from_fn_with_state(
            allowed_origins,
            require_valid_origin,
        ));

    Router::new()
        .route("/otp/request", post(request_otp))
        .route("/otp/verify", post(verify_otp))
        .merge(session_routes)
}

async fn current_session(Extension(principal): Extension<AuthenticatedPrincipal>) -> Response {
    let mut permissions: Vec<&str> = principal.permissions().collect();
    permissions.sort_unstable();

    let mut response = (
        StatusCode::OK,
        Json(serde_json::json!({
            "code": "AUTHENTICATED",
            "user_id": principal.user_id,
            "session_id": principal.session_id,
            "audience": principal.audience.as_str(),
            "permissions": permissions,
        })),
    )
        .into_response();
    response
        .headers_mut()
        .insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

async fn list_sessions(
    State(state): State<AppState>,
    Extension(principal): Extension<AuthenticatedPrincipal>,
) -> Response {
    let Some(list_sessions) = state.auth.list_active_sessions() else {
        return session_unavailable();
    };

    let sessions = match list_sessions
        .execute(principal.user_id, principal.audience, Utc::now())
        .await
    {
        Ok(sessions) => sessions,
        Err(error) => {
            tracing::error!(error = %error, "Failed to list active Auth sessions");
            return ApiError::internal_server_error().into_response();
        }
    };

    let items: Vec<_> = sessions
        .into_iter()
        .map(|session| {
            serde_json::json!({
                "id": session.id,
                "audience": session.audience.as_str(),
                "device_name": session.device_name,
                "user_agent": session.user_agent,
                "ip_address": session.ip_address.map(|address| address.to_string()),
                "created_at": session.created_at,
                "last_seen_at": session.last_seen_at,
                "idle_expires_at": session.idle_expires_at,
                "absolute_expires_at": session.absolute_expires_at,
                "is_current": session.id == principal.session_id,
            })
        })
        .collect();

    let mut response = (
        StatusCode::OK,
        Json(serde_json::json!({
            "code": "ACTIVE_SESSIONS_RETRIEVED",
            "items": items,
        })),
    )
        .into_response();
    response
        .headers_mut()
        .insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

async fn logout(
    State(state): State<AppState>,
    Extension(principal): Extension<AuthenticatedPrincipal>,
) -> Response {
    let Some(revoke) = state.auth.revoke_session() else {
        return session_unavailable();
    };

    if let Err(error) = revoke
        .execute(principal.session_id, principal.user_id, Utc::now())
        .await
    {
        tracing::error!(error = %error, "Failed to revoke Auth session");
        return ApiError::internal_server_error().into_response();
    }

    session_revoked_response(principal.audience, "SESSION_REVOKED")
}

async fn logout_all(
    State(state): State<AppState>,
    Extension(principal): Extension<AuthenticatedPrincipal>,
) -> Response {
    let Some(revoke_all) = state.auth.revoke_all_sessions() else {
        return session_unavailable();
    };

    let revoked_count = match revoke_all
        .execute(principal.user_id, principal.audience, Utc::now())
        .await
    {
        Ok(count) => count,
        Err(error) => {
            tracing::error!(error = %error, "Failed to revoke all Auth sessions");
            return ApiError::internal_server_error().into_response();
        }
    };

    session_revoked_response_with_count(principal.audience, "ALL_SESSIONS_REVOKED", revoked_count)
}

async fn revoke_other_sessions(
    State(state): State<AppState>,
    Extension(principal): Extension<AuthenticatedPrincipal>,
) -> Response {
    let Some(revoke_others) = state.auth.revoke_other_sessions() else {
        return session_unavailable();
    };

    let revoked_count = match revoke_others
        .execute(
            principal.user_id,
            principal.audience,
            principal.session_id,
            Utc::now(),
        )
        .await
    {
        Ok(count) => count,
        Err(error) => {
            tracing::error!(error = %error, "Failed to revoke other Auth sessions");
            return ApiError::internal_server_error().into_response();
        }
    };

    session_revoked_response_with_count(principal.audience, "OTHER_SESSIONS_REVOKED", revoked_count)
}

fn session_unavailable() -> Response {
    ApiError::new(
        StatusCode::SERVICE_UNAVAILABLE,
        "AUTH_SESSION_UNAVAILABLE",
        "Session management is not configured",
    )
    .into_response()
}

fn session_revoked_response(audience: SessionAudience, code: &'static str) -> Response {
    session_revoked_response_with_count(audience, code, 1)
}

fn session_revoked_response_with_count(
    audience: SessionAudience,
    code: &'static str,
    revoked_count: u64,
) -> Response {
    let mut response = (
        StatusCode::OK,
        Json(serde_json::json!({
            "code": code,
            "revoked_count": revoked_count,
        })),
    )
        .into_response();
    let cookie = format!(
        "{}=; Path=/; HttpOnly; Secure; SameSite=Lax; Max-Age=0",
        audience.cookie_name()
    );
    match HeaderValue::from_str(&cookie) {
        Ok(value) => {
            response.headers_mut().insert(SET_COOKIE, value);
            response
                .headers_mut()
                .insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
            response
        }
        Err(error) => {
            tracing::error!(%error, "Failed to construct Auth logout cookie");
            ApiError::internal_server_error().into_response()
        }
    }
}

/// Cookie-authenticated state changes must carry a same-origin or explicitly
/// configured Origin. This blocks sibling-subdomain and cross-site CSRF while
/// allowing local HTTP development on loopback hosts.
async fn require_valid_origin(
    State(allowed_origins): State<Vec<String>>,
    request: Request,
    next: Next,
) -> Response {
    if matches!(
        request.method(),
        &axum::http::Method::GET | &axum::http::Method::HEAD | &axum::http::Method::OPTIONS
    ) {
        return next.run(request).await;
    }

    let origin = request
        .headers()
        .get(ORIGIN)
        .and_then(|value| value.to_str().ok());
    let host = request
        .headers()
        .get(HOST)
        .and_then(|value| value.to_str().ok());

    if origin.is_some_and(|origin| origin_is_allowed(origin, host, &allowed_origins)) {
        next.run(request).await
    } else {
        ApiError::new(
            StatusCode::FORBIDDEN,
            "CSRF_ORIGIN_REJECTED",
            "A valid same-origin or allowlisted Origin header is required",
        )
        .into_response()
    }
}

fn origin_is_allowed(origin: &str, host: Option<&str>, allowed_origins: &[String]) -> bool {
    if allowed_origins
        .iter()
        .any(|allowed| allowed.trim_end_matches('/') == origin)
    {
        return true;
    }

    let Some(host) = host else {
        return false;
    };
    let Ok(uri) = origin.parse::<Uri>() else {
        return false;
    };
    let Some(scheme) = uri.scheme_str() else {
        return false;
    };
    let Some(authority) = uri.authority() else {
        return false;
    };

    let is_secure = scheme.eq_ignore_ascii_case("https");
    let is_local_http = scheme.eq_ignore_ascii_case("http")
        && matches!(
            host.split(':').next().unwrap_or_default(),
            "localhost" | "127.0.0.1" | "[::1]"
        );

    (is_secure || is_local_http) && authority.as_str().eq_ignore_ascii_case(host)
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum OtpPurposeInput {
    CustomerLogin,
    AdminLogin,
}

impl From<OtpPurposeInput> for OtpPurpose {
    fn from(value: OtpPurposeInput) -> Self {
        match value {
            OtpPurposeInput::CustomerLogin => Self::CustomerLogin,
            OtpPurposeInput::AdminLogin => Self::AdminLogin,
        }
    }
}

#[derive(Debug, Deserialize)]
struct RequestOtpBody {
    phone_number: String,
    purpose: OtpPurposeInput,
}

#[derive(Debug, Deserialize)]
struct VerifyOtpBody {
    phone_number: String,
    purpose: OtpPurposeInput,
    code: String,
}

async fn request_otp(State(state): State<AppState>, Json(body): Json<RequestOtpBody>) -> Response {
    let Some(request_otp) = state.auth.request_otp() else {
        return otp_unavailable();
    };

    match request_otp
        .execute(
            RequestOtpInput {
                phone_number: body.phone_number,
                purpose: body.purpose.into(),
            },
            Utc::now(),
        )
        .await
    {
        Ok(()) => otp_request_accepted(),
        Err(OtpUseCaseError::InvalidInput(_)) => ApiError::bad_request(
            "INVALID_OTP_REQUEST",
            "The phone number or OTP request is invalid",
        )
        .into_response(),
        Err(OtpUseCaseError::Delivery(error)) => {
            // Do not let a delivery failure reveal whether the requested
            // phone number is eligible for the selected audience.
            tracing::warn!(error = %error, "OTP delivery failed");
            otp_request_accepted()
        }
        Err(OtpUseCaseError::Repository(_)) => ApiError::internal_server_error().into_response(),
    }
}

async fn verify_otp(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<VerifyOtpBody>,
) -> Response {
    let Some(complete_login) = state.auth.complete_otp_login() else {
        return otp_unavailable();
    };

    let now = Utc::now();
    let metadata = SessionMetadata {
        device_name: None,
        user_agent: headers
            .get(USER_AGENT)
            .and_then(|value| value.to_str().ok())
            .map(|value| value.chars().take(512).collect()),
        // Do not trust X-Forwarded-For without an explicit trusted-proxy policy.
        ip_address: None,
    };

    let issued = match complete_login
        .execute(
            CompleteOtpLoginInput {
                phone_number: body.phone_number,
                purpose: body.purpose.into(),
                code: body.code,
                metadata,
            },
            now,
        )
        .await
    {
        Ok(issued) => issued,
        Err(CompleteOtpLoginError::InvalidCredentials) => {
            return ApiError::new(
                StatusCode::UNAUTHORIZED,
                "INVALID_OTP",
                "The one-time code is invalid or expired",
            )
            .into_response();
        }
        Err(CompleteOtpLoginError::Otp(OtpUseCaseError::InvalidInput(_))) => {
            return ApiError::bad_request(
                "INVALID_OTP_REQUEST",
                "The phone number or one-time code is invalid",
            )
            .into_response();
        }
        Err(error) => {
            tracing::error!(error = %error, "Auth OTP login failed");
            return ApiError::internal_server_error().into_response();
        }
    };

    let audience = match body.purpose {
        OtpPurposeInput::CustomerLogin => OtpPurpose::CustomerLogin,
        OtpPurposeInput::AdminLogin => OtpPurpose::AdminLogin,
    };
    let cookie_name = match audience {
        OtpPurpose::CustomerLogin => "__Host-customer_session",
        OtpPurpose::AdminLogin => "__Host-admin_session",
    };
    let max_age = issued
        .absolute_expires_at
        .signed_duration_since(now)
        .num_seconds()
        .max(0);
    let cookie = format!(
        "{cookie_name}={}; Path=/; HttpOnly; Secure; SameSite=Lax; Max-Age={max_age}",
        issued.token.expose()
    );

    let mut response = (
        StatusCode::OK,
        Json(serde_json::json!({
            "code": "AUTHENTICATED",
            "audience": match audience {
                OtpPurpose::CustomerLogin => "customer",
                OtpPurpose::AdminLogin => "admin",
            },
            "expires_at": issued.absolute_expires_at,
        })),
    )
        .into_response();

    match HeaderValue::from_str(&cookie) {
        Ok(value) => {
            response.headers_mut().insert(SET_COOKIE, value);
            response
                .headers_mut()
                .insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
            response
        }
        Err(error) => {
            tracing::error!(%error, "Failed to construct Auth session cookie");
            ApiError::internal_server_error().into_response()
        }
    }
}

fn otp_unavailable() -> Response {
    ApiError::new(
        StatusCode::SERVICE_UNAVAILABLE,
        "OTP_AUTH_UNAVAILABLE",
        "OTP authentication is not enabled on this server",
    )
    .into_response()
}

fn otp_request_accepted() -> Response {
    let mut response = (
        StatusCode::ACCEPTED,
        Json(serde_json::json!({
            "code": "OTP_REQUEST_ACCEPTED",
            "detail": "If this phone number is eligible, a one-time code will be sent."
        })),
    )
        .into_response();
    response
        .headers_mut()
        .insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

#[cfg(test)]
mod origin_tests {
    use super::*;

    #[test]
    fn accepts_https_same_origin() {
        assert!(origin_is_allowed(
            "https://shop.example.com",
            Some("shop.example.com"),
            &[],
        ));
    }

    #[test]
    fn accepts_explicitly_allowlisted_cross_origin() {
        let allowed = vec!["https://admin.example.com".to_owned()];
        assert!(origin_is_allowed(
            "https://admin.example.com",
            Some("api.example.com"),
            &allowed,
        ));
    }

    #[test]
    fn rejects_sibling_subdomain_and_non_loopback_http_origins() {
        assert!(!origin_is_allowed(
            "https://evil.example.com",
            Some("shop.example.com"),
            &[],
        ));
        assert!(!origin_is_allowed(
            "http://shop.example.com",
            Some("shop.example.com"),
            &[],
        ));
    }

    #[test]
    fn allows_local_http_development() {
        assert!(origin_is_allowed(
            "http://localhost:3000",
            Some("localhost:3000"),
            &[],
        ));
    }

    #[test]
    fn rejects_missing_host_and_malformed_origins() {
        assert!(!origin_is_allowed("https://shop.example.com", None, &[]));
        assert!(!origin_is_allowed("null", Some("shop.example.com"), &[]));
    }
}

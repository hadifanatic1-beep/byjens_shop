use axum::{
    Json, Router,
    extract::State,
    http::{
        HeaderMap, HeaderValue, StatusCode,
        header::{CACHE_CONTROL, SET_COOKIE, USER_AGENT},
    },
    response::{IntoResponse, Response},
    routing::post,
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
        domain::OtpPurpose,
    },
    shared::http::error::ApiError,
};

pub fn auth_routes() -> Router<AppState> {
    Router::new()
        .route("/otp/request", post(request_otp))
        .route("/otp/verify", post(verify_otp))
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

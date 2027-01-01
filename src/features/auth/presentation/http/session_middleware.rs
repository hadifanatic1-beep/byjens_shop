//! Resolves the audience-specific host cookie into a trusted principal.
//!
//! Mount this middleware only on the matching customer/admin route group.
//! Cookie issuance and host routing remain the responsibility of the HTTP
//! handlers/router configuration.

use std::sync::Arc;

use axum::{
    extract::{Request, State},
    http::{HeaderMap, StatusCode, header::COOKIE},
    middleware::Next,
    response::{IntoResponse, Response},
};
use chrono::Utc;

use crate::{
    features::auth::{
        application::ValidateSession,
        domain::{AuthenticatedPrincipal, SessionAudience},
    },
    shared::http::error::ApiError,
};

#[derive(Clone)]
pub struct SessionAuthenticationState {
    validator: Option<Arc<ValidateSession>>,
    audience: Option<SessionAudience>,
}

impl SessionAuthenticationState {
    pub fn new(validator: Arc<ValidateSession>, audience: SessionAudience) -> Self {
        Self {
            validator: Some(validator),
            audience: Some(audience),
        }
    }

    /// Accepts exactly one of the two audience-specific session cookies.
    /// Supplying both cookies is ambiguous and therefore unauthenticated.
    pub fn any_audience(validator: Option<Arc<ValidateSession>>) -> Self {
        Self {
            validator,
            audience: None,
        }
    }
}

/// Validates the cookie for this route group's audience and inserts the
/// resulting principal into request extensions for downstream guards/handlers.
pub async fn authenticate_session(
    State(state): State<SessionAuthenticationState>,
    mut request: Request,
    next: Next,
) -> Response {
    let (raw_token, audience) = match state.audience {
        Some(audience) => {
            let Some(token) = extract_session_token(request.headers(), audience.cookie_name()) else {
                return unauthorized();
            };
            (token, audience)
        }
        None => {
            let customer = extract_session_token(
                request.headers(),
                SessionAudience::Customer.cookie_name(),
            );
            let admin =
                extract_session_token(request.headers(), SessionAudience::Admin.cookie_name());
            match (customer, admin) {
                (Some(token), None) => (token, SessionAudience::Customer),
                (None, Some(token)) => (token, SessionAudience::Admin),
                // No credential or credentials for both audiences.
                _ => return unauthorized(),
            }
        }
    };

    let Some(validator) = state.validator.as_ref() else {
        return ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "AUTH_SESSION_UNAVAILABLE",
            "Session authentication is not configured",
        )
        .into_response();
    };

    let principal = match validator.execute(&raw_token, audience, Utc::now()).await {
        Ok(Some(principal)) => principal,
        Ok(None) => return unauthorized(),
        Err(error) => {
            tracing::error!(error = %error, "Failed to validate Auth session");
            return ApiError::internal_server_error()
                .with_internal_detail(error.to_string())
                .into_response();
        }
    };

    request
        .extensions_mut()
        .insert::<AuthenticatedPrincipal>(principal);
    next.run(request).await
}

fn extract_session_token(headers: &HeaderMap, cookie_name: &str) -> Option<String> {
    let mut found = None;

    for header in headers.get_all(COOKIE).iter() {
        let raw = header.to_str().ok()?;
        for pair in raw.split(';') {
            let Some((name, value)) = pair.trim().split_once('=') else {
                continue;
            };

            if name.trim() == cookie_name {
                // Duplicate credentials are ambiguous and must not be resolved
                // by trusting whichever cookie happens to appear first.
                if found.is_some() {
                    return None;
                }
                found = Some(value.trim().to_owned());
            }
        }
    }

    found
}

fn unauthorized() -> Response {
    ApiError::new(
        axum::http::StatusCode::UNAUTHORIZED,
        "UNAUTHENTICATED",
        "Authentication is required",
    )
    .into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::{HeaderValue, header::COOKIE};

    #[test]
    fn extracts_only_the_cookie_for_the_requested_audience() {
        let mut headers = HeaderMap::new();
        headers.insert(
            COOKIE,
            HeaderValue::from_static(
                "theme=dark; __Host-customer_session=customer-token; __Host-admin_session=admin-token",
            ),
        );

        assert_eq!(
            extract_session_token(&headers, SessionAudience::Customer.cookie_name()),
            Some("customer-token".to_owned())
        );
        assert_eq!(
            extract_session_token(&headers, SessionAudience::Admin.cookie_name()),
            Some("admin-token".to_owned())
        );
    }

    #[test]
    fn rejects_duplicate_session_cookies() {
        let mut headers = HeaderMap::new();
        headers.append(
            COOKIE,
            HeaderValue::from_static("__Host-admin_session=first"),
        );
        headers.append(
            COOKIE,
            HeaderValue::from_static("__Host-admin_session=second"),
        );

        assert_eq!(
            extract_session_token(&headers, SessionAudience::Admin.cookie_name()),
            None
        );
    }

    #[test]
    fn does_not_accept_a_customer_cookie_as_an_admin_cookie() {
        let mut headers = HeaderMap::new();
        headers.insert(
            COOKIE,
            HeaderValue::from_static("__Host-customer_session=customer-token"),
        );

        assert_eq!(
            extract_session_token(&headers, SessionAudience::Admin.cookie_name()),
            None
        );
    }
}

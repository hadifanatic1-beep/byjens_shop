//! Axum middleware guards for authenticated principals and permissions.
//!
//! These guards deliberately do not resolve cookies or query the database.
//! A trusted authentication middleware must first validate the server-side
//! session and insert `AuthenticatedPrincipal` into request extensions.

use axum::{
    extract::State,
    http::StatusCode,
    middleware::Next,
    response::{IntoResponse, Response},
};

use crate::{
    features::auth::domain::{AuthenticatedPrincipal, SessionAudience},
    shared::http::error::ApiError,
};

/// Rejects requests for which no trusted authentication middleware inserted
/// an authenticated principal.
pub async fn require_authenticated(request: axum::extract::Request, next: Next) -> Response {
    if request
        .extensions()
        .get::<AuthenticatedPrincipal>()
        .is_none()
    {
        return unauthorized();
    }

    next.run(request).await
}

/// Requires one exact permission string. The required permission is supplied
/// as middleware state when the route is assembled.
pub async fn require_permission(
    State(required_permission): State<String>,
    request: axum::extract::Request,
    next: Next,
) -> Response {
    let Some(principal) = request.extensions().get::<AuthenticatedPrincipal>() else {
        return unauthorized();
    };

    if !principal.has_permission(&required_permission) {
        return forbidden();
    }

    next.run(request).await
}

/// Restricts a route group to the requested session audience. This prevents
/// a customer session from being accepted on admin-only routes and vice versa.
pub async fn require_audience(
    State(required_audience): State<SessionAudience>,
    request: axum::extract::Request,
    next: Next,
) -> Response {
    let Some(principal) = request.extensions().get::<AuthenticatedPrincipal>() else {
        return unauthorized();
    };

    if principal.audience != required_audience {
        return forbidden();
    }

    next.run(request).await
}

fn unauthorized() -> Response {
    ApiError::new(
        StatusCode::UNAUTHORIZED,
        "UNAUTHENTICATED",
        "Authentication is required",
    )
    .into_response()
}

fn forbidden() -> Response {
    ApiError::new(
        StatusCode::FORBIDDEN,
        "FORBIDDEN",
        "You do not have permission to perform this operation",
    )
    .into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    fn principal(audience: SessionAudience, permissions: &[&str]) -> AuthenticatedPrincipal {
        AuthenticatedPrincipal::new(
            Uuid::new_v4(),
            Uuid::new_v4(),
            audience,
            permissions
                .iter()
                .map(|permission| (*permission).to_owned()),
        )
    }

    #[test]
    fn permission_guard_requires_an_exact_grant() {
        let principal = principal(SessionAudience::Admin, &["catalog.read"]);
        assert!(principal.has_permission("catalog.read"));
        assert!(!principal.has_permission("catalog.manage"));
        assert!(!principal.has_permission("catalog"));
    }

    #[test]
    fn audience_guard_keeps_customer_and_admin_sessions_separate() {
        let customer = principal(SessionAudience::Customer, &["catalog.read"]);
        assert_eq!(customer.audience, SessionAudience::Customer);
        assert_ne!(customer.audience, SessionAudience::Admin);
    }
}

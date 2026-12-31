//! Framework-independent authentication and authorization primitives.

use std::collections::HashSet;

use uuid::Uuid;

/// A session is bound to one hostname audience. Customer sessions are
/// never accepted by the admin host, and admin sessions are never
/// accepted by the storefront host.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionAudience {
    Customer,
    Admin,
}

impl SessionAudience {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Customer => "customer",
            Self::Admin => "admin",
        }
    }
}

/// Identity established by a validated, non-revoked server-side session.
#[derive(Debug, Clone)]
pub struct AuthenticatedPrincipal {
    pub user_id: Uuid,
    pub session_id: Uuid,
    pub audience: SessionAudience,
    permissions: HashSet<String>,
}

impl AuthenticatedPrincipal {
    pub fn new(
        user_id: Uuid,
        session_id: Uuid,
        audience: SessionAudience,
        permissions: impl IntoIterator<Item = String>,
    ) -> Self {
        Self {
            user_id,
            session_id,
            audience,
            permissions: permissions.into_iter().collect(),
        }
    }

    pub fn has_permission(&self, permission: &str) -> bool {
        self.permissions.contains(permission)
    }

    pub fn permissions(&self) -> impl Iterator<Item = &str> {
        self.permissions.iter().map(String::as_str)
    }

    pub fn is_admin(&self) -> bool {
        self.audience == SessionAudience::Admin
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn principal_checks_permissions_exactly() {
        let principal = AuthenticatedPrincipal::new(
            Uuid::new_v4(),
            Uuid::new_v4(),
            SessionAudience::Admin,
            ["catalog.manage".to_owned(), "orders.read".to_owned()],
        );

        assert!(principal.has_permission("catalog.manage"));
        assert!(principal.has_permission("orders.read"));
        assert!(!principal.has_permission("orders.manage"));
        assert!(!principal.has_permission("catalog"));
    }

    #[test]
    fn customer_principal_is_not_admin() {
        let principal = AuthenticatedPrincipal::new(
            Uuid::new_v4(),
            Uuid::new_v4(),
            SessionAudience::Customer,
            ["catalog.read".to_owned()],
        );

        assert!(!principal.is_admin());
        assert_eq!(principal.audience.as_str(), "customer");
    }
}

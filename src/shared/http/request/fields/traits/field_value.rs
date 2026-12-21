use crate::shared::http::request::fields::{Nullable, Optional, Required};

/// Gives validators uniform read access to a field, whatever its
/// presence/absence wrapper is.
pub trait FieldValue<T> {
    /// Returns a reference to the contained value, if present.
    fn as_optional_ref(&self) -> Option<&T>;
}

impl<T> FieldValue<T> for T {
    fn as_optional_ref(&self) -> Option<&T> {
        Some(self)
    }
}

impl<T> FieldValue<T> for Optional<T> {
    fn as_optional_ref(&self) -> Option<&T> {
        match self {
            Optional::Missing => None,
            Optional::Value(value) => Some(value),
        }
    }
}

impl<T> FieldValue<T> for Nullable<T> {
    fn as_optional_ref(&self) -> Option<&T> {
        match self {
            Nullable::Missing | Nullable::Null => None,
            Nullable::Value(value) => Some(value),
        }
    }
}

impl<T> FieldValue<T> for Required<T> {
    fn as_optional_ref(&self) -> Option<&T> {
        match self {
            Required::Null => None,
            Required::Value(value) => Some(value),
        }
    }
}

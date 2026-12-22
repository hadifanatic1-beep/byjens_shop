use serde::{Deserialize, Deserializer};

use crate::shared::patch::FieldPatch;

/// A request field that may be omitted, explicitly `null`, or carry a value.
///
/// - `Missing`: key was not present in the payload.
/// - `Null`: key was present and set to `null`.
/// - `Value(T)`: key was present with a value.
///
/// Use it with `#[serde(default)]` so an omitted key maps to `Missing`.
#[derive(Debug, Default)]
pub enum Nullable<T> {
    #[default]
    Missing,
    Null,
    Value(T),
}

impl<T> Nullable<T> {
    pub fn into_option(self) -> Option<T> {
        match self {
            Self::Value(value) => Some(value),
            Self::Missing | Self::Null => None,
        }
    }

    pub fn is_missing(&self) -> bool {
        matches!(self, Self::Missing)
    }

    pub fn is_null(&self) -> bool {
        matches!(self, Self::Null)
    }
}

impl<'de, T> Deserialize<'de> for Nullable<T>
where
    T: Deserialize<'de>,
{
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        Ok(match Option::<T>::deserialize(deserializer)? {
            Some(value) => Self::Value(value),
            None => Self::Null,
        })
    }
}

/// The application-layer patch spelling of a [`Nullable`] field:
/// `Missing` becomes unchanged, `Null` becomes clear, and
/// `Value(value)` becomes set to `value`.
impl<T> From<Nullable<T>> for FieldPatch<T> {
    fn from(field: Nullable<T>) -> Self {
        match field {
            Nullable::Missing => Self::Unchanged,
            Nullable::Null => Self::Clear,
            Nullable::Value(value) => Self::Set(value),
        }
    }
}

/// A request field that may be omitted but must not be `null`.
///
/// - `Missing`: key was not present in the payload.
/// - `Value(T)`: key was present with a value.
///
/// An explicit `null` is rejected during deserialization.
#[derive(Debug, Default)]
pub enum Optional<T> {
    #[default]
    Missing,
    Value(T),
}

impl<T> Optional<T> {
    pub fn into_option(self) -> Option<T> {
        match self {
            Self::Missing => None,
            Self::Value(value) => Some(value),
        }
    }

    pub fn is_missing(&self) -> bool {
        matches!(self, Self::Missing)
    }
}

impl<'de, T> Deserialize<'de> for Optional<T>
where
    T: Deserialize<'de>,
{
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        Option::<T>::deserialize(deserializer)?
            .map(Self::Value)
            .ok_or_else(|| serde::de::Error::custom("null is not allowed"))
    }
}

/// A request field that must be present but may be `null`.
///
/// - `Null`: key was present and set to `null`.
/// - `Value(T)`: key was present with a value.
///
/// A missing key is rejected. Because `#[serde(default)]` cannot be used with
/// this type, annotate the field with
/// `#[serde(deserialize_with = "Required::deserialize")]`.
#[derive(Debug)]
pub enum Required<T> {
    Null,
    Value(T),
}

impl<T> Required<T> {
    pub fn into_option(self) -> Option<T> {
        match self {
            Self::Null => None,
            Self::Value(value) => Some(value),
        }
    }

    pub fn is_null(&self) -> bool {
        matches!(self, Self::Null)
    }
}

impl<'de, T> Deserialize<'de> for Required<T>
where
    T: Deserialize<'de>,
{
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        Ok(match Option::<T>::deserialize(deserializer)? {
            Some(value) => Self::Value(value),
            None => Self::Null,
        })
    }
}

pub type NullableField<T> = Nullable<T>;
pub type OptionalField<T> = Optional<T>;
pub type RequiredField<T> = Required<T>;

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

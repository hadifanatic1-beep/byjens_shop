use serde::{Deserialize, Deserializer};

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

    /// Converts to a patch value: `None` means "leave untouched",
    /// `Some(None)` means "set to null", `Some(Some(v))` means "set to v".
    pub fn into_patch(self) -> Option<Option<T>> {
        match self {
            Self::Missing => None,
            Self::Null => Some(None),
            Self::Value(value) => Some(Some(value)),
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

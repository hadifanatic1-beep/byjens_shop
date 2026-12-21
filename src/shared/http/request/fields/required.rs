use serde::{Deserialize, Deserializer};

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

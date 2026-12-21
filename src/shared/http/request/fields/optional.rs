use serde::{Deserialize, Deserializer};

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

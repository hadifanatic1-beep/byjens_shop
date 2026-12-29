use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum AxisConfigVersionNoError {
    #[error("Axis configuration version number must be positive")]
    NotPositive,
}

/// Monotonic, per-product-type version number of an axis
/// configuration: 1 for the first version, increasing by one for
/// every subsequently created draft.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AxisConfigVersionNo(i32);

impl AxisConfigVersionNo {
    pub fn new(value: i32) -> Result<Self, AxisConfigVersionNoError> {
        if value <= 0 {
            return Err(AxisConfigVersionNoError::NotPositive);
        }

        Ok(Self(value))
    }

    pub const fn value(self) -> i32 {
        self.0
    }
}

impl std::fmt::Display for AxisConfigVersionNo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

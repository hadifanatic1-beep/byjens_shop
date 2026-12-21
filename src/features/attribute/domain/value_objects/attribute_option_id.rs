use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AttributeOptionId(Uuid);

impl AttributeOptionId {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }

    pub const fn from_uuid(value: Uuid) -> Self {
        Self(value)
    }

    pub const fn value(self) -> Uuid {
        self.0
    }
}

impl Default for AttributeOptionId {
    fn default() -> Self {
        Self::new()
    }
}

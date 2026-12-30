use uuid::Uuid;

/// Identity of an `attribute` aggregate.
///
/// Defined in the shared kernel because `product` references attributes
/// by id; the `attribute` feature re-exports it from its domain.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AttributeId(Uuid);

impl AttributeId {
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

impl Default for AttributeId {
    fn default() -> Self {
        Self::new()
    }
}

/// Identity of an `attribute_option` entity.
///
/// Defined in the shared kernel because `product` references attribute
/// options by id; the `attribute` feature re-exports it from its domain.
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

/// Identity of a `category` aggregate.
///
/// Defined in the shared kernel because `product` references a category
/// by id; the `category` feature re-exports it from its domain.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CategoryId(Uuid);

impl CategoryId {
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

impl Default for CategoryId {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Display for CategoryId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Identity of a `product_type` aggregate.
///
/// Defined in the shared kernel because `product` references a product
/// type by id; the `product_type` feature re-exports it from its domain.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ProductTypeId(Uuid);

impl ProductTypeId {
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

impl Default for ProductTypeId {
    fn default() -> Self {
        Self::new()
    }
}

/// Identity of a product type's axis configuration version (Phase C).
///
/// Defined in the shared kernel because `product` binds every product to
/// the version its product type published at creation time; the
/// `product_type` feature re-exports it from its domain so there is
/// still exactly one definition of the identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ProductTypeAxisConfigVersionId(Uuid);

impl ProductTypeAxisConfigVersionId {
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

impl Default for ProductTypeAxisConfigVersionId {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Display for ProductTypeAxisConfigVersionId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

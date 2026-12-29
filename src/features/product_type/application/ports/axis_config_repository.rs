use chrono::{DateTime, Utc};

use crate::{
    features::product_type::domain::{
        AxisConfig, AxisConfigError, AxisConfigVersionId,
    },
    shared::kernel::{AttributeId, ProductTypeId},
};

#[derive(Debug, thiserror::Error)]
pub enum AxisConfigRepositoryError {
    /// The product type does not exist.
    #[error("Product type was not found")]
    NotFound,

    /// The version does not exist, or belongs to another product
    /// type. The two cases are indistinguishable to callers.
    #[error("Axis configuration version was not found")]
    VersionNotFound,

    #[error("Product type is archived")]
    ProductTypeArchived,

    /// A draft already exists for this product type: at most one
    /// version may be editable at a time.
    #[error("An axis configuration draft already exists for this product type")]
    DraftAlreadyExists,

    /// The version is sealed; sealed versions are immutable.
    #[error("Axis configuration version is already sealed")]
    VersionAlreadySealed,

    #[error("Attribute is already an axis in this axis configuration version")]
    DuplicateAxis,

    /// The attribute is not an axis of this draft version.
    #[error("Attribute is not an axis in this axis configuration version")]
    AxisNotFound,

    /// The attribute is not linked to this product type, so it
    /// cannot become one of its axes.
    #[error("Attribute is not attached to this product type")]
    AttributeNotLinked,

    /// At sealing time an axis attribute no longer exists.
    #[error("An axis attribute was not found")]
    AxisAttributeNotFound,

    /// At sealing time an axis attribute is not active.
    #[error("An axis attribute is not active")]
    AxisAttributeNotActive,

    /// At sealing time an axis attribute is not a select attribute.
    #[error("An axis attribute is not a select attribute")]
    AxisAttributeNotSelect,

    /// At sealing time an axis attribute has no active option.
    #[error("A select axis attribute must have at least one active option")]
    AxisAttributeNoActiveOptions,

    #[error(transparent)]
    Domain(#[from] AxisConfigError),

    #[error("Invalid axis configuration data stored in database: {0}")]
    InvalidStoredData(String),

    #[error("Axis configuration storage operation failed")]
    Storage(#[source] Box<dyn std::error::Error + Send + Sync>),
}

/// Outbound port for axis configuration versions.
///
/// Every mutating method runs in one transaction and takes locks
/// in the feature-wide order: product type row first, then the
/// version row, then (for sealing) attribute rows sorted by id.
/// Holding the product type row lock serializes against
/// attach/detach and lifecycle transitions (which take the same
/// lock first); holding attribute row locks serializes against
/// concurrent attribute lifecycle/option changes.
#[cfg_attr(test, mockall::automock)]
#[async_trait::async_trait]
pub trait AxisConfigRepository: Send + Sync {
    /// Creates the single editable draft for a product type.
    /// `now` timestamps the draft. The current (sealed) version
    /// pointer is not touched.
    async fn create_draft(
        &self,
        product_type_id: ProductTypeId,
        now: DateTime<Utc>,
    ) -> Result<AxisConfig, AxisConfigRepositoryError>;

    /// Adds an attribute as an axis of the draft version. The
    /// attribute must be linked to this product type (rechecked
    /// under the locks); select-ness is pre-validated by the use
    /// case and revalidated at sealing.
    async fn add_axis(
        &self,
        product_type_id: ProductTypeId,
        version_id: AxisConfigVersionId,
        attribute_id: AttributeId,
    ) -> Result<(), AxisConfigRepositoryError>;

    /// Removes an axis from the draft version.
    async fn remove_axis(
        &self,
        product_type_id: ProductTypeId,
        version_id: AxisConfigVersionId,
        attribute_id: AttributeId,
    ) -> Result<(), AxisConfigRepositoryError>;

    /// Atomically seals the draft and publishes it as the product
    /// type's current version. Under the locks, every axis
    /// attribute is revalidated: it must exist, be active, be
    /// select, and have at least one active option. On any
    /// failure nothing changes: the version stays an editable
    /// draft and the current pointer keeps referencing the
    /// previous sealed version.
    async fn seal_and_publish(
        &self,
        product_type_id: ProductTypeId,
        version_id: AxisConfigVersionId,
        now: DateTime<Utc>,
    ) -> Result<AxisConfig, AxisConfigRepositoryError>;
}

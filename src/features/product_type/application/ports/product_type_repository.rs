use chrono::{DateTime, Utc};

use crate::{
    features::product_type::{
        application::read_models::ProductTypeAttributeLink,
        domain::{ProductType, ProductTypeCode, ProductTypeError},
    },
    shared::kernel::{AttributeId, ProductTypeId},
};

#[derive(Debug, thiserror::Error)]
pub enum ProductTypeRepositoryError {
    #[error("Product type code already exists")]
    DuplicateCode,

    #[error("Product type was not found")]
    NotFound,

    #[error("Product type was modified concurrently")]
    Conflict,

    #[error("Attribute is already attached to this product type")]
    DuplicateAttributeLink,

    #[error("Attribute is not attached to this product type")]
    AttributeLinkNotFound,

    #[error("Attribute was not found")]
    AttributeNotFound,

    #[error("Product type is archived")]
    ProductTypeArchived,

    #[error("Product type has variants; its variant axis configuration cannot change")]
    ProductTypeHasVariants,

    /// A currently linked attribute no longer exists.
    #[error("A linked attribute was not found")]
    LinkedAttributeNotFound,

    /// A linked attribute blocks activation under the activation
    /// policy: it is archived, or it is draft while required or a
    /// variant axis.
    #[error("A linked attribute is not active")]
    LinkedAttributeNotActive,

    /// A variant-axis link points at a non-select attribute.
    #[error("Only select attributes can be variant axes")]
    VariantAxisRequiresSelectAttribute,

    /// The link is referenced by an axis configuration version
    /// (draft or sealed). Axis history is permanent, so such a
    /// link can never be detached.
    #[error("Attribute is referenced by an axis configuration version and cannot be detached")]
    AttributeReferencedByAxisConfig,

    #[error(transparent)]
    Domain(#[from] ProductTypeError),

    #[error("Invalid product type data stored in database: {0}")]
    InvalidStoredData(String),

    #[error("Product type storage operation failed")]
    Storage(#[source] Box<dyn std::error::Error + Send + Sync>),
}

#[cfg_attr(test, mockall::automock)]
#[async_trait::async_trait]
pub trait ProductTypeRepository: Send + Sync {
    async fn insert(&self, product_type: ProductType) -> Result<(), ProductTypeRepositoryError>;

    async fn find_by_id(
        &self,
        id: ProductTypeId,
    ) -> Result<Option<ProductType>, ProductTypeRepositoryError>;

    async fn find_by_code(
        &self,
        code: &ProductTypeCode,
    ) -> Result<Option<ProductType>, ProductTypeRepositoryError>;

    async fn update(
        &self,
        product_type: ProductType,
        expected_updated_at: DateTime<Utc>,
    ) -> Result<ProductType, ProductTypeRepositoryError>;

    /// Atomically activates `product_type` (expected to already
    /// carry the domain-level activation): in one transaction it
    /// locks the product type row, re-reads the current attribute
    /// links, locks every linked attribute row in id order, and
    /// revalidates the activation policy against that locked
    /// state before applying the status transition.
    ///
    /// Holding the product type row lock serializes against
    /// concurrent attach/detach (which take the same lock first),
    /// and holding the attribute row locks serializes against
    /// concurrent attribute lifecycle updates (which take those
    /// locks first) — so the validated link set and attribute
    /// states are exactly the committed ones at the moment the
    /// transition commits, with no second pool checkout.
    ///
    /// Policy: a missing or archived linked attribute always
    /// blocks; a required or variant-axis attribute must be
    /// active; a variant-axis attribute must be select; an
    /// optional non-axis draft attribute may remain linked.
    async fn activate(
        &self,
        product_type: ProductType,
        expected_updated_at: DateTime<Utc>,
    ) -> Result<ProductType, ProductTypeRepositoryError>;

    /// Attaches an attribute link inside a transaction that first
    /// locks the product type row. For axis attachments the
    /// existence of variants for the type is checked on the
    /// transaction's own connection under that lock, rejecting the
    /// change while the type has product variants.
    async fn attach_attribute(
        &self,
        product_type_id: ProductTypeId,
        attribute_id: AttributeId,
        is_required: bool,
        is_variant_axis: bool,
    ) -> Result<(), ProductTypeRepositoryError>;

    /// Detaches an attribute link under the product type row lock;
    /// for axis links the variant-existence check runs on the
    /// transaction's connection (see `attach_attribute`).
    async fn detach_attribute(
        &self,
        product_type_id: ProductTypeId,
        attribute_id: AttributeId,
    ) -> Result<(), ProductTypeRepositoryError>;

    async fn list_attribute_links(
        &self,
        product_type_id: ProductTypeId,
    ) -> Result<Vec<ProductTypeAttributeLink>, ProductTypeRepositoryError>;
}

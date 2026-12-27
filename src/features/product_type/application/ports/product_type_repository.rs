use std::sync::Arc;

use chrono::{DateTime, Utc};

use crate::{
    features::product_type::{
        application::{
            ports::ProductVariantCatalog,
            read_models::ProductTypeAttributeLink,
        },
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

    /// Attaches an attribute link inside a transaction that first
    /// locks the product type row. For axis attachments the
    /// `guard` is invoked under that lock to reject the change
    /// while the type has product variants.
    async fn attach_attribute(
        &self,
        product_type_id: ProductTypeId,
        attribute_id: AttributeId,
        is_required: bool,
        is_variant_axis: bool,
        guard: Arc<dyn ProductVariantCatalog>,
    ) -> Result<(), ProductTypeRepositoryError>;

    /// Detaches an attribute link under the product type row lock;
    /// for axis links the `guard` is invoked under the lock (see
    /// `attach_attribute`).
    async fn detach_attribute(
        &self,
        product_type_id: ProductTypeId,
        attribute_id: AttributeId,
        guard: Arc<dyn ProductVariantCatalog>,
    ) -> Result<(), ProductTypeRepositoryError>;

    async fn list_attribute_links(
        &self,
        product_type_id: ProductTypeId,
    ) -> Result<Vec<ProductTypeAttributeLink>, ProductTypeRepositoryError>;
}

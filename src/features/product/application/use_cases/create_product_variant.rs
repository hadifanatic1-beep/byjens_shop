use std::{collections::HashSet, sync::Arc};

use chrono::Utc;
use thiserror::Error;

use crate::{
    features::product::{
        application::ports::{
            AttributeCatalog, AttributeCatalogError, AttributeValueCandidate,
            AttributeValueRejection, ProductRepository, ProductRepositoryError, ProductTypeCatalog,
            ProductTypeCatalogError, ProductVariantRepository, ProductVariantRepositoryError,
        },
        domain::{
            ProductError, ProductId, ProductVariant, ProductVariantId, VariantAttributeOption,
        },
    },
    shared::kernel::AttributeId,
};

pub struct CreateProductVariantCommand {
    pub product_id: ProductId,
    pub sku: Option<String>,
    pub price_minor: i64,
    pub stock_quantity: i64,
    pub options: Vec<VariantAttributeOption>,
}

#[derive(Debug, Error)]
pub enum CreateProductVariantError {
    #[error("Product not found")]
    ProductNotFound,

    #[error("Product type was not found")]
    ProductTypeNotFound,

    #[error("Product type is not active")]
    ProductTypeNotActive,

    #[error("Product type has no variant axes")]
    ProductTypeHasNoVariantAxes,

    #[error("Variant combination contains an attribute that is not a variant axis")]
    AttributeNotAxis,

    #[error("Variant combination does not cover every variant axis")]
    CombinationIncomplete,

    #[error("Variant combination contains the same attribute more than once")]
    DuplicateAttribute,

    #[error("Product still has product-level values for variant axis attributes")]
    ProductHasAxisValues,

    #[error("Variant axes changed while the variant was being created")]
    VariantAxesChanged,

    #[error("A variant with this combination already exists for the product")]
    CombinationAlreadyExists,

    #[error("A variant with this SKU already exists")]
    SkuAlreadyExists,

    #[error(transparent)]
    InvalidOption(#[from] AttributeValueRejection),

    #[error("Failed to load attribute")]
    AttributeCatalogUnavailable(#[source] AttributeCatalogError),

    #[error("Unexpected error while loading product type")]
    ProductTypeCatalogUnavailable(#[source] ProductTypeCatalogError),

    #[error("Unexpected error while loading the product")]
    UnexpectedProductLoad(#[source] ProductRepositoryError),

    #[error(transparent)]
    Domain(#[from] ProductError),

    #[error("Unexpected error while creating the product variant")]
    Repository(#[source] ProductVariantRepositoryError),
}

pub struct CreateProductVariant {
    product_repository: Arc<dyn ProductRepository>,
    variant_repository: Arc<dyn ProductVariantRepository>,
    attribute_catalog: Arc<dyn AttributeCatalog>,
    product_type_catalog: Arc<dyn ProductTypeCatalog>,
}

impl CreateProductVariant {
    pub fn new(
        product_repository: Arc<dyn ProductRepository>,
        variant_repository: Arc<dyn ProductVariantRepository>,
        attribute_catalog: Arc<dyn AttributeCatalog>,
        product_type_catalog: Arc<dyn ProductTypeCatalog>,
    ) -> Self {
        Self {
            product_repository,
            variant_repository,
            attribute_catalog,
            product_type_catalog,
        }
    }

    pub async fn execute(
        &self,
        command: CreateProductVariantCommand,
    ) -> Result<ProductVariant, CreateProductVariantError> {
        let product = self
            .product_repository
            .find_by_id(command.product_id)
            .await
            .map_err(|error| match error {
                ProductRepositoryError::NotFound => CreateProductVariantError::ProductNotFound,
                other => CreateProductVariantError::UnexpectedProductLoad(other),
            })?
            .ok_or(CreateProductVariantError::ProductNotFound)?;

        let snapshot = self
            .product_type_catalog
            .product_type_snapshot(product.product_type_id())
            .await
            .map_err(CreateProductVariantError::ProductTypeCatalogUnavailable)?
            .ok_or(CreateProductVariantError::ProductTypeNotFound)?;

        if !snapshot.status.is_active() {
            return Err(CreateProductVariantError::ProductTypeNotActive);
        }

        let axis_attribute_ids: HashSet<AttributeId> = snapshot
            .attributes
            .iter()
            .filter(|link| link.is_variant_axis)
            .map(|link| link.attribute_id)
            .collect();

        if axis_attribute_ids.is_empty() {
            return Err(CreateProductVariantError::ProductTypeHasNoVariantAxes);
        }

        let combination_attribute_ids: HashSet<AttributeId> = command
            .options
            .iter()
            .map(|option| option.attribute_id)
            .collect();

        if combination_attribute_ids.len() != command.options.len() {
            return Err(CreateProductVariantError::DuplicateAttribute);
        }

        if !combination_attribute_ids
            .iter()
            .all(|attribute_id| axis_attribute_ids.contains(attribute_id))
        {
            return Err(CreateProductVariantError::AttributeNotAxis);
        }

        if combination_attribute_ids != axis_attribute_ids {
            return Err(CreateProductVariantError::CombinationIncomplete);
        }

        // D-A fast path: becoming Variable must not strand
        // product-level axis values. The repository rechecks this
        // authoritatively under the product lock.
        let has_variants = self
            .variant_repository
            .has_variants(command.product_id)
            .await
            .map_err(CreateProductVariantError::Repository)?;

        if !has_variants
            && product
                .attribute_values()
                .iter()
                .any(|value| axis_attribute_ids.contains(&value.attribute_id()))
        {
            return Err(CreateProductVariantError::ProductHasAxisValues);
        }

        let candidates: Vec<(AttributeId, AttributeValueCandidate)> = command
            .options
            .iter()
            .map(|option| {
                (
                    option.attribute_id,
                    AttributeValueCandidate::OptionValue(option.option_id),
                )
            })
            .collect();

        let validated = self
            .attribute_catalog
            .validate_attribute_values(candidates)
            .await
            .map_err(CreateProductVariantError::AttributeCatalogUnavailable)?;

        for result in validated {
            result?;
        }

        let variant = ProductVariant::create(
            ProductVariantId::new(),
            command.product_id,
            command.sku,
            command.price_minor,
            command.stock_quantity,
            command.options,
            Utc::now(),
        )
        .map_err(|error| match error {
            ProductError::DuplicateVariantAttribute => {
                CreateProductVariantError::DuplicateAttribute
            },
            ProductError::EmptyVariantCombination => {
                CreateProductVariantError::CombinationIncomplete
            }
            other => CreateProductVariantError::Domain(other),
        })?;

        self.variant_repository
            .insert(variant.clone(), Arc::clone(&self.product_type_catalog))
            .await
            .map_err(|error| match error {
                ProductVariantRepositoryError::NotFound => {
                    CreateProductVariantError::ProductNotFound
                }
                ProductVariantRepositoryError::ProductTypeNotActive => {
                    CreateProductVariantError::ProductTypeNotActive
                }
                ProductVariantRepositoryError::ProductHasAxisValues => {
                    CreateProductVariantError::ProductHasAxisValues
                }
                ProductVariantRepositoryError::VariantAxesChanged => {
                    CreateProductVariantError::VariantAxesChanged
                }
                ProductVariantRepositoryError::DuplicateCombination => {
                    CreateProductVariantError::CombinationAlreadyExists
                }
                ProductVariantRepositoryError::DuplicateSku => {
                    CreateProductVariantError::SkuAlreadyExists
                }
                other => CreateProductVariantError::Repository(other),
            })?;

        Ok(variant)
    }
}

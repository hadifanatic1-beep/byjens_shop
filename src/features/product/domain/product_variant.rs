use std::collections::HashSet;

use chrono::{DateTime, Utc};

use crate::{
    features::product::constraints::PRODUCT_VARIANT_SKU_MAX_LENGTH,
    shared::kernel::{AttributeId, AttributeOptionId},
};

use super::{
    error::ProductError,
    value_objects::{ProductId, ProductVariantId},
};

/// One axis selection of a variant: the chosen option of one
/// variant-axis attribute.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct VariantAttributeOption {
    pub attribute_id: AttributeId,
    pub option_id: AttributeOptionId,
}

/// The canonical identity of a combination: `attribute:option` pairs
/// sorted by attribute id, joined with `;`. Order-independent by
/// construction — the same combination always produces the same key.
pub fn canonical_combination_key(options: &[VariantAttributeOption]) -> String {
    let mut sorted: Vec<VariantAttributeOption> = options.to_vec();
    sorted.sort_by_key(|option| option.attribute_id.value());

    sorted
        .iter()
        .map(|option| {
            format!(
                "{}:{}",
                option.attribute_id.value(),
                option.option_id.value()
            )
        })
        .collect::<Vec<_>>()
        .join(";")
}

/// Normalizes a variant SKU: trims whitespace, maps empty to `None`,
/// and enforces the maximum length. Original casing is preserved;
/// case-insensitive uniqueness is enforced by the database index on
/// `lower(sku)`.
pub fn normalize_variant_sku(sku: Option<String>) -> Result<Option<String>, ProductError> {
    let Some(sku) = sku else {
        return Ok(None);
    };

    let trimmed = sku.trim();

    if trimmed.is_empty() {
        return Ok(None);
    }

    if trimmed.chars().count() > PRODUCT_VARIANT_SKU_MAX_LENGTH {
        return Err(ProductError::VariantSkuTooLong {
            max: PRODUCT_VARIANT_SKU_MAX_LENGTH,
        });
    }

    Ok(Some(trimmed.to_owned()))
}

/// A sellable variant of a product, defined by exactly one selected
/// option per variant-axis attribute of the product type. The
/// combination is immutable after creation; only SKU, price, and
/// stock can change. Currency is never stored here — it belongs to
/// the product and is shared by all variants.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProductVariant {
    id: ProductVariantId,
    product_id: ProductId,
    sku: Option<String>,
    price_minor: i64,
    stock_quantity: i64,
    combination: Vec<VariantAttributeOption>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl ProductVariant {
    pub fn create(
        id: ProductVariantId,
        product_id: ProductId,
        sku: Option<String>,
        price_minor: i64,
        stock_quantity: i64,
        combination: Vec<VariantAttributeOption>,
        now: DateTime<Utc>,
    ) -> Result<Self, ProductError> {
        Self::ensure_non_negative_price(price_minor)?;
        Self::ensure_non_negative_stock(stock_quantity)?;
        let combination = Self::normalize_combination(combination)?;
        let sku = normalize_variant_sku(sku)?;

        Ok(Self {
            id,
            product_id,
            sku,
            price_minor,
            stock_quantity,
            combination,
            created_at: now,
            updated_at: now,
        })
    }

    /// Reconstitutes a variant from persisted data. The combination
    /// is validated structurally (non-empty, one option per attribute)
    /// but completeness against the *current* axis configuration is
    /// an application-layer concern at creation time.
    #[allow(clippy::too_many_arguments)]
    pub fn reconstitute(
        id: ProductVariantId,
        product_id: ProductId,
        sku: Option<String>,
        price_minor: i64,
        stock_quantity: i64,
        combination: Vec<VariantAttributeOption>,
        created_at: DateTime<Utc>,
        updated_at: DateTime<Utc>,
    ) -> Result<Self, ProductError> {
        Self::ensure_non_negative_price(price_minor)?;
        Self::ensure_non_negative_stock(stock_quantity)?;
        let combination = Self::normalize_combination(combination)?;
        let sku = normalize_variant_sku(sku)?;

        Ok(Self {
            id,
            product_id,
            sku,
            price_minor,
            stock_quantity,
            combination,
            created_at,
            updated_at,
        })
    }

    pub fn id(&self) -> ProductVariantId {
        self.id
    }

    pub fn product_id(&self) -> ProductId {
        self.product_id
    }

    pub fn sku(&self) -> Option<&str> {
        self.sku.as_deref()
    }

    pub fn price_minor(&self) -> i64 {
        self.price_minor
    }

    pub fn stock_quantity(&self) -> i64 {
        self.stock_quantity
    }

    pub fn combination(&self) -> &[VariantAttributeOption] {
        &self.combination
    }

    /// The canonical identity of this variant's combination.
    pub fn combination_key(&self) -> String {
        canonical_combination_key(&self.combination)
    }

    pub fn created_at(&self) -> DateTime<Utc> {
        self.created_at
    }

    pub fn updated_at(&self) -> DateTime<Utc> {
        self.updated_at
    }

    pub fn change_price(&mut self, price_minor: i64) -> Result<(), ProductError> {
        Self::ensure_non_negative_price(price_minor)?;
        self.price_minor = price_minor;
        Ok(())
    }

    pub fn change_stock_quantity(&mut self, stock_quantity: i64) -> Result<(), ProductError> {
        Self::ensure_non_negative_stock(stock_quantity)?;
        self.stock_quantity = stock_quantity;
        Ok(())
    }

    pub fn change_sku(&mut self, sku: Option<String>) -> Result<(), ProductError> {
        self.sku = normalize_variant_sku(sku)?;
        Ok(())
    }

    fn ensure_non_negative_price(price_minor: i64) -> Result<(), ProductError> {
        if price_minor < 0 {
            return Err(ProductError::InvalidPrice);
        }
        Ok(())
    }

    fn ensure_non_negative_stock(stock_quantity: i64) -> Result<(), ProductError> {
        if stock_quantity < 0 {
            return Err(ProductError::InvalidStockQuantity);
        }
        Ok(())
    }

    /// Sorts the combination canonically (by attribute id) and
    /// rejects empty combinations and duplicate attributes.
    fn normalize_combination(
        combination: Vec<VariantAttributeOption>,
    ) -> Result<Vec<VariantAttributeOption>, ProductError> {
        if combination.is_empty() {
            return Err(ProductError::EmptyVariantCombination);
        }

        let mut seen = HashSet::new();
        for option in &combination {
            if !seen.insert(option.attribute_id) {
                return Err(ProductError::DuplicateVariantAttribute);
            }
        }

        let mut sorted = combination;
        sorted.sort_by_key(|option| option.attribute_id.value());
        Ok(sorted)
    }
}

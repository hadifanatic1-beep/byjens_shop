use chrono::{DateTime, Utc};

use super::value_objects::{ProductId, ProductVariantId, SellableItemId};

/// The exactly-one owner of a sellable item.
///
/// The owner is part of the type, so an item with no owner, two
/// owners, or a product-and-variant owner combination cannot be
/// represented at all. Which owner an item must have is the
/// cardinality invariant (a Simple product owns one product-level
/// item; each variant of a Variable product owns one item), not a
/// property of this type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SellableItemOwner {
    Product(ProductId),
    ProductVariant(ProductVariantId),
}

impl SellableItemOwner {
    pub fn product_id(self) -> Option<ProductId> {
        match self {
            Self::Product(product_id) => Some(product_id),
            Self::ProductVariant(_) => None,
        }
    }

    pub fn product_variant_id(self) -> Option<ProductVariantId> {
        match self {
            Self::Product(_) => None,
            Self::ProductVariant(variant_id) => Some(variant_id),
        }
    }
}

/// The stable purchasable identity owned by a product.
///
/// Lightweight by design: identity plus its exactly-one owner
/// (see [`SellableItemOwner`]). It is not an independent aggregate
/// with a lifecycle of its own, so it deliberately carries none of
/// the facts owned elsewhere:
///
/// * price, currency, and SKU stay on `Product` (Simple) or
///   `ProductVariant` (Variable) — never duplicated here;
/// * the variant attribute combination stays on `ProductVariant`;
/// * stock, warehouses, reservations, and inventory policy belong
///   to the future Inventory feature, which will reference this
///   identity through an integration contract.
///
/// Because the identity never changes for as long as its owner
/// exists, updates to the owning product or variant never rewrite
/// this row: a product-level item is created with its product and
/// removed when the product becomes Variable (a variant-level
/// item takes its place), and a product-level item is created
/// again if the last variant is deleted. The database enforces
/// the cardinality invariant with a deferred constraint trigger
/// at transaction commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SellableItem {
    id: SellableItemId,
    owner: SellableItemOwner,
    created_at: DateTime<Utc>,
}

impl SellableItem {
    /// Creates a new sellable item for the given owner.
    pub fn create(id: SellableItemId, owner: SellableItemOwner, now: DateTime<Utc>) -> Self {
        Self {
            id,
            owner,
            created_at: now,
        }
    }

    /// Reconstitutes a sellable item from persisted data. The
    /// owner already guarantees exactly one owner by construction.
    pub fn reconstitute(
        id: SellableItemId,
        owner: SellableItemOwner,
        created_at: DateTime<Utc>,
    ) -> Self {
        Self {
            id,
            owner,
            created_at,
        }
    }

    pub fn id(&self) -> SellableItemId {
        self.id
    }

    pub fn owner(&self) -> SellableItemOwner {
        self.owner
    }

    /// The owning product, when this is a product-level item of
    /// a Simple product.
    pub fn product_id(&self) -> Option<ProductId> {
        self.owner.product_id()
    }

    /// The owning variant, when this is a variant-level item of
    /// a Variable product.
    pub fn product_variant_id(&self) -> Option<ProductVariantId> {
        self.owner.product_variant_id()
    }

    pub fn created_at(&self) -> DateTime<Utc> {
        self.created_at
    }
}

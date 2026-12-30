use crate::features::product::{
    domain::{ProductId, ProductVariantId, SellableItem, SellableItemId, SellableItemOwner},
    infrastructure::persistence::models::SellableItemRow,
};

/// Maps a stored row back to the domain item. The exactly-one-owner
/// CHECK constraint should make the conflicting arms unreachable;
/// they are reported as corrupted stored data instead of being
/// guessed at.
pub fn map_sellable_item_row(row: SellableItemRow) -> Result<SellableItem, String> {
    let owner = match (row.product_id, row.product_variant_id) {
        (Some(product_id), None) => SellableItemOwner::Product(ProductId::from_uuid(product_id)),
        (None, Some(variant_id)) => {
            SellableItemOwner::ProductVariant(ProductVariantId::from_uuid(variant_id))
        }
        _ => {
            return Err(
                "Stored sellable item must have exactly one owner (product XOR variant)"
                    .to_owned(),
            )
        }
    };

    Ok(SellableItem::reconstitute(
        SellableItemId::from_uuid(row.id),
        owner,
        row.created_at,
    ))
}

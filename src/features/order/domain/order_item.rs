use super::{
    error::OrderDomainError,
    money::Money,
    value_objects::{OrderItemId, ProductId, ProductVariantId},
};

const TITLE_MAX: usize = 240;
const SKU_MAX: usize = 100;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrderItem {
    id: OrderItemId,
    product_id: ProductId,
    variant_id: Option<ProductVariantId>,
    sku_snapshot: Option<String>,
    title_snapshot: String,
    quantity: i64,
    unit_price: Money,
    line_total: Money,
    fulfilled_quantity: i64,
}

impl OrderItem {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: OrderItemId,
        product_id: ProductId,
        variant_id: Option<ProductVariantId>,
        sku_snapshot: Option<String>,
        title_snapshot: impl Into<String>,
        quantity: i64,
        unit_price: Money,
    ) -> std::result::Result<Self, OrderDomainError> {
        if quantity <= 0 {
            return Err(OrderDomainError::InvalidQuantity);
        }

        let title_snapshot = title_snapshot.into().trim().to_owned();
        if title_snapshot.is_empty() || title_snapshot.chars().count() > TITLE_MAX {
            return Err(OrderDomainError::InvalidItemTitle);
        }

        let sku_snapshot = sku_snapshot
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty());
        if sku_snapshot
            .as_ref()
            .is_some_and(|value| value.chars().count() > SKU_MAX)
        {
            return Err(OrderDomainError::ItemSkuTooLong);
        }

        let line_total = unit_price.checked_mul(quantity)?;

        Ok(Self {
            id,
            product_id,
            variant_id,
            sku_snapshot,
            title_snapshot,
            quantity,
            unit_price,
            line_total,
            fulfilled_quantity: 0,
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub fn reconstitute(
        id: OrderItemId,
        product_id: ProductId,
        variant_id: Option<ProductVariantId>,
        sku_snapshot: Option<String>,
        title_snapshot: impl Into<String>,
        quantity: i64,
        fulfilled_quantity: i64,
        unit_price: Money,
    ) -> std::result::Result<Self, OrderDomainError> {
        let mut item = Self::new(
            id,
            product_id,
            variant_id,
            sku_snapshot,
            title_snapshot,
            quantity,
            unit_price,
        )?;
        if fulfilled_quantity < 0 || fulfilled_quantity > quantity {
            return Err(OrderDomainError::FulfillmentQuantityExceeded);
        }
        item.fulfilled_quantity = fulfilled_quantity;
        Ok(item)
    }

    pub fn id(&self) -> OrderItemId {
        self.id
    }

    pub fn product_id(&self) -> ProductId {
        self.product_id
    }

    pub fn variant_id(&self) -> Option<ProductVariantId> {
        self.variant_id
    }

    pub fn sku_snapshot(&self) -> Option<&str> {
        self.sku_snapshot.as_deref()
    }

    pub fn title_snapshot(&self) -> &str {
        &self.title_snapshot
    }

    pub fn quantity(&self) -> i64 {
        self.quantity
    }

    pub fn unit_price(&self) -> &Money {
        &self.unit_price
    }

    pub fn line_total(&self) -> &Money {
        &self.line_total
    }

    pub fn fulfilled_quantity(&self) -> i64 {
        self.fulfilled_quantity
    }

    pub fn remaining_quantity(&self) -> i64 {
        self.quantity - self.fulfilled_quantity
    }

    pub(crate) fn record_fulfillment(
        &mut self,
        quantity: i64,
    ) -> std::result::Result<(), OrderDomainError> {
        if quantity <= 0 {
            return Err(OrderDomainError::InvalidQuantity);
        }
        if quantity > self.remaining_quantity() {
            return Err(OrderDomainError::FulfillmentQuantityExceeded);
        }
        self.fulfilled_quantity = self
            .fulfilled_quantity
            .checked_add(quantity)
            .ok_or(OrderDomainError::MoneyOverflow)?;
        Ok(())
    }
}

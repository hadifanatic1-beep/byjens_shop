/// The **desired** inventory policy of a sellable item, as owned
/// by the catalog (Product feature). This is intent, not the
/// effective policy enforced by the future Inventory feature.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InventoryPolicy {
    StockManaged,
    NonStockManaged,
}

impl InventoryPolicy {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::StockManaged => "stock_managed",
            Self::NonStockManaged => "non_stock_managed",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "stock_managed" => Some(Self::StockManaged),
            "non_stock_managed" => Some(Self::NonStockManaged),
            _ => None,
        }
    }

    pub const fn is_stock_managed(self) -> bool {
        matches!(self, Self::StockManaged)
    }

    pub const fn is_non_stock_managed(self) -> bool {
        matches!(self, Self::NonStockManaged)
    }
}

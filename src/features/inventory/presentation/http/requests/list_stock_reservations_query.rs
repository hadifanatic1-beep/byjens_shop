use chrono::{DateTime, Utc};
use garde::Validate;
use serde::Deserialize;
use uuid::Uuid;

#[derive(Debug, Default, Deserialize, Validate)]
#[serde(default)]
pub struct ListStockReservationsQuery {
    #[garde(skip)]
    pub inventory_item_id: Option<Uuid>,
    #[garde(skip)]
    pub warehouse_id: Option<Uuid>,
    #[garde(skip)]
    pub reference_type: Option<String>,
    #[garde(skip)]
    pub reference_id: Option<Uuid>,
    #[garde(skip)]
    pub status: Option<String>,
    #[garde(skip)]
    pub expires_from: Option<DateTime<Utc>>,
    #[garde(skip)]
    pub expires_to: Option<DateTime<Utc>>,
    #[garde(skip)]
    pub page: Option<u32>,
    #[garde(skip)]
    pub per_page: Option<u32>,
}

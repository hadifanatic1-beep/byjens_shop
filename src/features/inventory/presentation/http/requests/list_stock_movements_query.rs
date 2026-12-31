use chrono::{DateTime, Utc};
use garde::Validate;
use serde::Deserialize;
use uuid::Uuid;

#[derive(Debug, Default, Deserialize, Validate)]
#[serde(default)]
pub struct ListStockMovementsQuery {
    #[garde(skip)]
    pub movement_type: Option<String>,
    #[garde(skip)]
    pub recorded_from: Option<DateTime<Utc>>,
    #[garde(skip)]
    pub recorded_to: Option<DateTime<Utc>>,
    #[garde(skip)]
    pub source_type: Option<String>,
    #[garde(skip)]
    pub source_id: Option<Uuid>,
    #[garde(skip)]
    pub page: Option<u32>,
    #[garde(skip)]
    pub per_page: Option<u32>,
}

use garde::Validate;
use serde::Deserialize;

#[derive(Debug, Default, Deserialize, Validate)]
#[serde(default)]
pub struct ExpireDueReservationsQuery {
    #[garde(skip)]
    pub limit: Option<u32>,
}

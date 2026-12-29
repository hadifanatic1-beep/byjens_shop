use chrono::{DateTime, Utc};
use serde::Serialize;
use uuid::Uuid;

use crate::features::product_type::application::read_models::{
    AxisConfigSnapshot, AxisConfigVersionSummary,
};

/// One axis configuration version with its ordered axis attribute
/// ids.
#[derive(Debug, Serialize)]
pub struct AxisConfigResponse {
    pub version_id: Uuid,
    pub product_type_id: Uuid,
    pub version_no: i32,
    pub status: String,
    pub axis_attribute_ids: Vec<Uuid>,
    pub created_at: DateTime<Utc>,
    pub sealed_at: Option<DateTime<Utc>>,
}

impl From<AxisConfigSnapshot> for AxisConfigResponse {
    fn from(snapshot: AxisConfigSnapshot) -> Self {
        Self {
            version_id: snapshot.version_id.value(),
            product_type_id: snapshot.product_type_id.value(),
            version_no: snapshot.version_no.value(),
            status: snapshot.status.as_str().to_owned(),
            axis_attribute_ids: snapshot
                .attribute_ids
                .into_iter()
                .map(|id| id.value())
                .collect(),
            created_at: snapshot.created_at,
            sealed_at: snapshot.sealed_at,
        }
    }
}

/// One entry of a product type's axis configuration history.
#[derive(Debug, Serialize)]
pub struct AxisConfigVersionListItemResponse {
    pub version_id: Uuid,
    pub version_no: i32,
    pub status: String,
    pub axis_count: usize,
    pub created_at: DateTime<Utc>,
    pub sealed_at: Option<DateTime<Utc>>,
}

impl From<AxisConfigVersionSummary> for AxisConfigVersionListItemResponse {
    fn from(summary: AxisConfigVersionSummary) -> Self {
        Self {
            version_id: summary.version_id.value(),
            version_no: summary.version_no.value(),
            status: summary.status.as_str().to_owned(),
            axis_count: summary.axis_count,
            created_at: summary.created_at,
            sealed_at: summary.sealed_at,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct AxisConfigVersionListResponse {
    pub items: Vec<AxisConfigVersionListItemResponse>,
}

impl From<Vec<AxisConfigVersionSummary>> for AxisConfigVersionListResponse {
    fn from(summaries: Vec<AxisConfigVersionSummary>) -> Self {
        Self {
            items: summaries
                .into_iter()
                .map(AxisConfigVersionListItemResponse::from)
                .collect(),
        }
    }
}

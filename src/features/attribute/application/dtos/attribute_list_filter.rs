use crate::{
    features::attribute::domain::value_objects::{AttributeDataType, AttributeStatus},
    shared::pagination::Pagination,
};

#[derive(Debug, Clone)]
pub struct AttributeListFilter {
    pub search: Option<String>,
    pub status: Option<AttributeStatus>,
    pub data_type: Option<AttributeDataType>,
    pub pagination: Pagination,
}

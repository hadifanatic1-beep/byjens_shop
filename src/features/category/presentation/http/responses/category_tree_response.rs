use crate::features::category::{
    application::CategoryTreeNode, presentation::responses::CategoryResponse,
};

#[derive(Debug, serde::Serialize)]
pub struct CategoryTreeResponse {
    #[serde(flatten)]
    pub category: CategoryResponse,
    pub children: Vec<CategoryTreeResponse>,
}

impl From<CategoryTreeNode> for CategoryTreeResponse {
    fn from(node: CategoryTreeNode) -> Self {
        Self {
            category: CategoryResponse::from(node.category),
            children: node.children.into_iter().map(Self::from).collect(),
        }
    }
}

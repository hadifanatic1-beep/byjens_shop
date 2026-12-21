use crate::features::category::domain::Category;

#[derive(Debug)]
pub struct CategoryTreeNode {
    pub category: Category,
    pub children: Vec<CategoryTreeNode>,
}

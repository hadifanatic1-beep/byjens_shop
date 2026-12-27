use std::sync::Arc;

use crate::features::category::application::{
    CategoryRepository, CreateCategory, DeleteCategory, GetCategoryAttributes, GetCategoryById,
    GetCategoryBySlug, GetCategoryChildren, GetCategorySubtree, GetCategoryTree,
    GetRootCategories, MoveCategoryToParent, ProductTypeCatalog, ReorderCategory,
    UpdateCategoryDetails,
};

#[derive(Clone)]
pub struct CategoryState {
    pub create_category: Arc<CreateCategory>,
    pub delete_category: Arc<DeleteCategory>,
    pub get_category_by_id: Arc<GetCategoryById>,
    pub get_category_by_slug: Arc<GetCategoryBySlug>,
    pub get_category_children: Arc<GetCategoryChildren>,
    pub get_category_subtree: Arc<GetCategorySubtree>,
    pub get_category_tree: Arc<GetCategoryTree>,
    pub get_root_categories: Arc<GetRootCategories>,
    pub move_category_to_parent: Arc<MoveCategoryToParent>,
    pub update_category_details: Arc<UpdateCategoryDetails>,
    pub get_category_attributes: Arc<GetCategoryAttributes>,
    pub reorder_category: Arc<ReorderCategory>,
}

impl CategoryState {
    pub fn new(
        repository: Arc<dyn CategoryRepository>,
        product_type_catalog: Arc<dyn ProductTypeCatalog>,
    ) -> Self {
        Self {
            create_category: Arc::new(CreateCategory::new(
                Arc::clone(&repository),
                Arc::clone(&product_type_catalog),
            )),
            delete_category: Arc::new(DeleteCategory::new(Arc::clone(&repository))),
            get_category_by_id: Arc::new(GetCategoryById::new(Arc::clone(&repository))),
            get_category_by_slug: Arc::new(GetCategoryBySlug::new(Arc::clone(&repository))),
            get_category_children: Arc::new(GetCategoryChildren::new(Arc::clone(&repository))),
            get_category_subtree: Arc::new(GetCategorySubtree::new(Arc::clone(&repository))),
            get_category_tree: Arc::new(GetCategoryTree::new(Arc::clone(&repository))),
            get_root_categories: Arc::new(GetRootCategories::new(Arc::clone(&repository))),
            move_category_to_parent: Arc::new(MoveCategoryToParent::new(Arc::clone(&repository))),
            update_category_details: Arc::new(UpdateCategoryDetails::new(
                Arc::clone(&repository),
                Arc::clone(&product_type_catalog),
            )),
            get_category_attributes: Arc::new(GetCategoryAttributes::new(
                repository,
                product_type_catalog,
            )),
            reorder_category: Arc::new(ReorderCategory::new(Arc::clone(&repository))),
        }
    }
}

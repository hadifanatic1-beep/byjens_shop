use std::sync::Arc;

use crate::features::category::application::{
    AttributeCatalog, CategoryFilterRepository, CategoryRepository, CreateCategory, DeleteCategory,
    GetCategoryAttributes, GetCategoryById, GetCategoryBySlug, GetCategoryChildren,
    GetCategorySubtree, GetCategoryTree, GetRootCategories, MoveCategoryToParent,
    ProductTypeCatalog, RemoveCategoryFilter, ReorderCategory, SeedCategoryFiltersFromProductType,
    SetCategoryFilters, UpdateCategoryDetails,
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
    pub set_category_filters: Arc<SetCategoryFilters>,
    pub remove_category_filter: Arc<RemoveCategoryFilter>,
    pub seed_category_filters_from_product_type: Arc<SeedCategoryFiltersFromProductType>,
    pub reorder_category: Arc<ReorderCategory>,
}

impl CategoryState {
    pub fn new(
        repository: Arc<dyn CategoryRepository>,
        filter_repository: Arc<dyn CategoryFilterRepository>,
        product_type_catalog: Arc<dyn ProductTypeCatalog>,
        attribute_catalog: Arc<dyn AttributeCatalog>,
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
                Arc::clone(&repository),
                Arc::clone(&filter_repository),
                Arc::clone(&attribute_catalog),
            )),
            set_category_filters: Arc::new(SetCategoryFilters::new(
                Arc::clone(&repository),
                Arc::clone(&filter_repository),
                Arc::clone(&attribute_catalog),
            )),
            seed_category_filters_from_product_type: Arc::new(
                SeedCategoryFiltersFromProductType::new(
                    Arc::clone(&repository),
                    Arc::clone(&filter_repository),
                    product_type_catalog,
                    attribute_catalog,
                ),
            ),
            remove_category_filter: Arc::new(RemoveCategoryFilter::new(
                Arc::clone(&repository),
                filter_repository,
            )),
            reorder_category: Arc::new(ReorderCategory::new(repository)),
        }
    }
}

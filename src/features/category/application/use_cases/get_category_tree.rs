use std::sync::Arc;

use thiserror::Error;

use crate::features::category::application::{
    CategoryRepository, CategoryRepositoryError, CategoryTreeNode,
    builders::category_tree_builder::{CategoryTreeBuilder, CategoryTreeBuilderError},
};

pub struct GetCategoryTree {
    repository: Arc<dyn CategoryRepository>,
}

impl GetCategoryTree {
    pub fn new(repository: Arc<dyn CategoryRepository>) -> Self {
        Self { repository }
    }

    pub async fn execute(&self) -> Result<Vec<CategoryTreeNode>, GetCategoryTreeError> {
        let categories = self
            .repository
            .find_tree_categories(None)
            .await
            .map_err(GetCategoryTreeError::Unexpected)?;

        let tree = CategoryTreeBuilder::new(categories).build_tree(None)?;

        Ok(tree)
    }
}

#[derive(Debug, Error)]
pub enum GetCategoryTreeError {
    #[error(transparent)]
    CategoryTreeBuilder(#[from] CategoryTreeBuilderError),

    #[error("Unexpected error while retrieving category tree")]
    Unexpected(#[source] CategoryRepositoryError),
}

#[cfg(test)]
mod tests {
    use mockall::predicate::*;

    use super::*;
    use crate::features::category::{
        application::MockCategoryRepository,
        domain::{
            Category, CategoryId,
            value_objects::{CategorySlug, CategorySort, CategoryTitleEn, CategoryTitleFa},
        },
    };

    fn create_category(
        title_fa: &str,
        title_en: &str,
        slug: &str,
        sort: i32,
        parent_id: Option<CategoryId>,
    ) -> Category {
        Category::create(title_fa, title_en, slug, None, sort, parent_id, None).unwrap()
    }

    fn reconstitute_category(
        id: CategoryId,
        title_fa: &str,
        title_en: &str,
        slug: &str,
        sort: i32,
        parent_id: Option<CategoryId>,
    ) -> Category {
        Category::reconstitute(
            id,
            CategoryTitleFa::new(title_fa).unwrap(),
            CategoryTitleEn::new(title_en).unwrap(),
            CategorySlug::new(slug).unwrap(),
            None,
            CategorySort::new(sort),
            parent_id,
            None,
            chrono::Utc::now(),
            chrono::Utc::now(),
        )
        .unwrap()
    }

    #[tokio::test]
    async fn should_return_tree_builder_error_when_circular_hierarchy_exists() {
        let first_id = CategoryId::new();
        let second_id = CategoryId::new();

        let first = reconstitute_category(first_id, "اول", "First", "first", 1, Some(second_id));
        let second = reconstitute_category(second_id, "دوم", "Second", "second", 2, Some(first_id));

        let mut repository = MockCategoryRepository::new();

        repository
            .expect_find_tree_categories()
            .with(eq(None))
            .times(1)
            .returning(move |_| Ok(vec![first.clone(), second.clone()]));

        let use_case = GetCategoryTree::new(Arc::new(repository));

        let result = use_case.execute().await;

        assert!(matches!(
            result,
            Err(GetCategoryTreeError::CategoryTreeBuilder(
                CategoryTreeBuilderError::CircularHierarchy(_)
            ))
        ));
    }

    #[tokio::test]
    async fn should_return_tree_builder_error_when_parent_category_is_missing() {
        let missing_parent_id = CategoryId::new();
        let child_id = CategoryId::new();

        let child = reconstitute_category(
            child_id,
            "موبایل",
            "Mobile Phones",
            "mobile-phones",
            1,
            Some(missing_parent_id),
        );

        let mut repository = MockCategoryRepository::new();

        repository
            .expect_find_tree_categories()
            .with(eq(None))
            .times(1)
            .returning(move |_| Ok(vec![child.clone()]));

        let use_case = GetCategoryTree::new(Arc::new(repository));

        let result = use_case.execute().await;

        assert!(matches!(
            result,
            Err(GetCategoryTreeError::CategoryTreeBuilder(
                CategoryTreeBuilderError::ParentNodeMissing {
                    category_id,
                    parent_id,
                }
            ))
            if category_id == child_id && parent_id == missing_parent_id
        ));
    }

    #[tokio::test]
    async fn should_return_category_tree_with_root_and_children() {
        let root = create_category("الکترونیک", "Electronics", "electronics", 1, None);
        let root_id = root.id();

        let child = create_category("موبایل", "Mobile Phones", "mobile-phones", 1, Some(root_id));
        let child_id = child.id();

        let categories = vec![root, child];

        let mut repository = MockCategoryRepository::new();

        repository
            .expect_find_tree_categories()
            .with(eq(None))
            .times(1)
            .returning(move |_| Ok(categories.clone()));

        let use_case = GetCategoryTree::new(Arc::new(repository));

        let tree = use_case.execute().await.unwrap();

        assert_eq!(tree.len(), 1);

        let root_node = &tree[0];
        assert_eq!(root_node.category.id(), root_id);
        assert_eq!(root_node.category.title_en().as_str(), "Electronics");
        assert_eq!(root_node.category.slug().as_str(), "electronics");
        assert_eq!(root_node.children.len(), 1);

        let child_node = &root_node.children[0];
        assert_eq!(child_node.category.id(), child_id);
        assert_eq!(child_node.category.title_en().as_str(), "Mobile Phones");
        assert_eq!(child_node.category.slug().as_str(), "mobile-phones");
        assert!(child_node.children.is_empty());
    }

    #[tokio::test]
    async fn should_return_empty_tree_when_no_categories_exist() {
        let mut repository = MockCategoryRepository::new();

        repository
            .expect_find_tree_categories()
            .with(eq(None))
            .times(1)
            .returning(|_| Ok(vec![]));

        let use_case = GetCategoryTree::new(Arc::new(repository));

        let tree = use_case.execute().await.unwrap();

        assert!(tree.is_empty());
    }

    #[tokio::test]
    async fn should_return_unexpected_when_repository_returns_storage_error() {
        let mut repository = MockCategoryRepository::new();

        repository
            .expect_find_tree_categories()
            .with(eq(None))
            .times(1)
            .returning(|_| {
                Err(CategoryRepositoryError::Storage(Box::new(
                    std::io::Error::other("database error"),
                )))
            });

        let use_case = GetCategoryTree::new(Arc::new(repository));

        let result = use_case.execute().await;

        assert!(matches!(
            result,
            Err(GetCategoryTreeError::Unexpected(
                CategoryRepositoryError::Storage(_)
            ))
        ));
    }

    #[tokio::test]
    async fn should_return_unexpected_when_repository_returns_invalid_stored_data() {
        let mut repository = MockCategoryRepository::new();

        repository
            .expect_find_tree_categories()
            .with(eq(None))
            .times(1)
            .returning(|_| {
                Err(CategoryRepositoryError::InvalidStoredData(
                    "corrupted tree row".to_string(),
                ))
            });

        let use_case = GetCategoryTree::new(Arc::new(repository));

        let result = use_case.execute().await;

        assert!(matches!(
            result,
            Err(GetCategoryTreeError::Unexpected(
                CategoryRepositoryError::InvalidStoredData(_)
            ))
        ));
    }
}

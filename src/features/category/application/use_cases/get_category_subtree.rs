use std::sync::Arc;

use thiserror::Error;

use crate::features::category::{
    application::{
        CategoryRepository, CategoryRepositoryError, CategoryTreeNode,
        builders::category_tree_builder::{CategoryTreeBuilder, CategoryTreeBuilderError},
    },
    domain::CategoryId,
};

#[derive(Debug, Error)]
pub enum GetCategorySubtreeError {
    #[error(transparent)]
    TreeBuilder(#[from] CategoryTreeBuilderError),

    #[error("Unexpected error while retrieving category subtree")]
    Unexpected(#[source] CategoryRepositoryError),

    #[error("Root category not found: {0:?}")]
    RootCategoryNotFound(CategoryId),
}

pub struct GetCategorySubtree {
    repository: Arc<dyn CategoryRepository>,
}

impl GetCategorySubtree {
    pub fn new(repository: Arc<dyn CategoryRepository>) -> Self {
        Self { repository }
    }

    pub async fn execute(
        &self,
        root_id: CategoryId,
    ) -> Result<CategoryTreeNode, GetCategorySubtreeError> {
        let categories = self
            .repository
            .find_tree_categories(Some(root_id))
            .await
            .map_err(|error| match error {
                CategoryRepositoryError::NotFound => {
                    GetCategorySubtreeError::RootCategoryNotFound(root_id)
                }
                other => GetCategorySubtreeError::Unexpected(other),
            })?;

        // Make sure the requested root exists in the returned collection.
        if !categories.iter().any(|category| category.id() == root_id) {
            return Err(GetCategorySubtreeError::RootCategoryNotFound(root_id));
        }

        let tree = CategoryTreeBuilder::new(categories).build_tree(Some(root_id))?;

        tree.into_iter()
            .next()
            .ok_or(GetCategorySubtreeError::RootCategoryNotFound(root_id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::features::category::{
        application::MockCategoryRepository,
        domain::{Category, CategoryId},
    };

    use mockall::predicate::*;

    fn create_category(
        title_fa: &str,
        title_en: &str,
        slug: &str,
        sort: i32,
        parent_id: Option<CategoryId>,
    ) -> Category {
        Category::create(title_fa, title_en, slug, None, sort, parent_id, None).unwrap()
    }

    #[tokio::test]
    async fn should_return_tree_builder_error_when_parent_is_missing() {
        // Arrange
        let root = create_category("الکترونیک", "Electronics", "electronics", 1, None);

        let root_id = root.id();
        let missing_parent_id = CategoryId::new();

        let child = create_category("موبایل", "Phones", "phones", 1, Some(missing_parent_id));

        let child_id = child.id();

        let mut repository = MockCategoryRepository::new();

        repository
            .expect_find_tree_categories()
            .with(eq(Some(root_id)))
            .times(1)
            .returning(move |_| Ok(vec![root.clone(), child.clone()]));

        let use_case = GetCategorySubtree::new(Arc::new(repository));

        // Act
        let result = use_case.execute(root_id).await;

        // Assert
        assert!(matches!(
            result,
            Err(GetCategorySubtreeError::TreeBuilder(
                CategoryTreeBuilderError::ParentNodeMissing {
                    category_id,
                    parent_id,
                }
            ))
            if category_id == child_id && parent_id == missing_parent_id
        ));
    }

    #[tokio::test]
    async fn should_return_category_subtree_with_children() {
        // Arrange
        let external_parent_id = CategoryId::new();

        let root = create_category("موبایل", "Phones", "phones", 1, Some(external_parent_id));

        let root_id = root.id();

        let child = create_category(
            "گوشی هوشمند",
            "Smartphones",
            "smartphones",
            1,
            Some(root_id),
        );

        let child_id = child.id();

        let grandchild = create_category("اندروید", "Android", "android", 1, Some(child_id));

        let mut repository = MockCategoryRepository::new();

        repository
            .expect_find_tree_categories()
            .with(eq(Some(root_id)))
            .times(1)
            .returning(move |_| Ok(vec![root.clone(), child.clone(), grandchild.clone()]));

        let use_case = GetCategorySubtree::new(Arc::new(repository));

        // Act
        let result = use_case.execute(root_id).await;

        // Assert
        let subtree = result.unwrap();

        assert_eq!(subtree.category.id(), root_id);
        assert_eq!(subtree.category.title_en().as_str(), "Phones");

        assert_eq!(subtree.children.len(), 1);

        let child_node = &subtree.children[0];

        assert_eq!(child_node.category.id(), child_id);
        assert_eq!(child_node.category.title_en().as_str(), "Smartphones");

        assert_eq!(child_node.children.len(), 1);

        assert_eq!(
            child_node.children[0].category.title_en().as_str(),
            "Android"
        );
    }

    #[tokio::test]
    async fn should_return_root_category_not_found_when_root_does_not_exist() {
        // Arrange
        let root_id = CategoryId::new();

        let mut repository = MockCategoryRepository::new();

        repository
            .expect_find_tree_categories()
            .with(eq(Some(root_id)))
            .times(1)
            .returning(|_| Ok(vec![]));

        let use_case = GetCategorySubtree::new(Arc::new(repository));

        // Act
        let result = use_case.execute(root_id).await;

        // Assert
        assert!(matches!(
            result,
            Err(GetCategorySubtreeError::RootCategoryNotFound(id))
                if id == root_id
        ));
    }

    #[tokio::test]
    async fn should_return_unexpected_when_repository_returns_storage_error() {
        // Arrange
        let root_id = CategoryId::new();

        let mut repository = MockCategoryRepository::new();

        repository
            .expect_find_tree_categories()
            .with(eq(Some(root_id)))
            .times(1)
            .returning(|_| {
                Err(CategoryRepositoryError::Storage(Box::new(
                    std::io::Error::other("database error"),
                )))
            });

        let use_case = GetCategorySubtree::new(Arc::new(repository));

        // Act
        let result = use_case.execute(root_id).await;

        // Assert
        assert!(matches!(
            result,
            Err(GetCategorySubtreeError::Unexpected(
                CategoryRepositoryError::Storage(_)
            ))
        ));
    }

    #[tokio::test]
    async fn should_return_unexpected_when_repository_returns_invalid_stored_data() {
        // Arrange
        let root_id = CategoryId::new();

        let mut repository = MockCategoryRepository::new();

        repository
            .expect_find_tree_categories()
            .with(eq(Some(root_id)))
            .times(1)
            .returning(|_| {
                Err(CategoryRepositoryError::InvalidStoredData(
                    "invalid stored category".to_string(),
                ))
            });

        let use_case = GetCategorySubtree::new(Arc::new(repository));

        // Act
        let result = use_case.execute(root_id).await;

        // Assert
        assert!(matches!(
            result,
            Err(GetCategorySubtreeError::Unexpected(
                CategoryRepositoryError::InvalidStoredData(_)
            ))
        ));
    }
}

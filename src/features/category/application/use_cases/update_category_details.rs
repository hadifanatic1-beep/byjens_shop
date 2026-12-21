use std::sync::Arc;

use crate::{
    features::category::{
        application::{CategoryRepository, CategoryRepositoryError},
        domain::{Category, CategoryError, CategoryId, CategoryUpdate},
    },
    shared::http::request::fields::NullableField,
};

pub struct UpdateCategoryDetails {
    repository: Arc<dyn CategoryRepository>,
}

impl UpdateCategoryDetails {
    pub fn new(repository: Arc<dyn CategoryRepository>) -> Self {
        Self { repository }
    }

    pub async fn execute(
        &self,
        input: UpdateCategoryDetailsCommand,
    ) -> Result<Category, UpdateCategoryDetailsError> {
        let mut category = self
            .repository
            .find_by_id(input.id)
            .await
            .map_err(UpdateCategoryDetailsError::Unexpected)?
            .ok_or(UpdateCategoryDetailsError::CategoryNotFound)?;

        let description = match input.description {
            NullableField::Missing => None,
            NullableField::Null => Some(None),
            NullableField::Value(description) => Some(Some(description)),
        };

        category.update(CategoryUpdate {
            title_fa: input.title_fa,
            title_en: input.title_en,
            slug: input.slug,
            description,
            sort: None,
        })?;

        self.repository
            .update_details(category)
            .await
            .map_err(|error| match error {
                CategoryRepositoryError::NotFound => UpdateCategoryDetailsError::CategoryNotFound,
                CategoryRepositoryError::Duplicate => UpdateCategoryDetailsError::DuplicateSlug,
                other => UpdateCategoryDetailsError::Unexpected(other),
            })
    }
}

pub struct UpdateCategoryDetailsCommand {
    pub id: CategoryId,
    pub title_fa: Option<String>,
    pub title_en: Option<String>,
    pub slug: Option<String>,
    pub description: NullableField<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum UpdateCategoryDetailsError {
    #[error("Category not found")]
    CategoryNotFound,

    #[error("Category slug already exists")]
    DuplicateSlug,

    #[error(transparent)]
    Domain(#[from] CategoryError),

    #[error("Unexpected error while updating category details")]
    Unexpected(#[source] CategoryRepositoryError),
}

#[cfg(test)]
mod tests {
    use mockall::predicate::*;

    use super::*;
    use crate::features::category::{application::MockCategoryRepository, domain::Category};

    fn create_category() -> Category {
        Category::create(
            "الکترونیک",
            "Electronics",
            "electronics",
            Some("Old description".to_string()),
            1,
            None,
        )
        .unwrap()
    }

    fn create_input(id: CategoryId) -> UpdateCategoryDetailsCommand {
        UpdateCategoryDetailsCommand {
            id,
            title_fa: None,
            title_en: None,
            slug: None,
            description: NullableField::Missing,
        }
    }

    #[tokio::test]
    async fn should_update_all_category_details() {
        let category = create_category();
        let category_id = category.id();

        let mut repository = MockCategoryRepository::new();

        repository
            .expect_find_by_id()
            .with(eq(category_id))
            .times(1)
            .returning(move |_| Ok(Some(category.clone())));

        repository
            .expect_update_details()
            .times(1)
            .returning(|category| {
                assert_eq!(category.title_fa().as_str(), "الکترونیک جدید");
                assert_eq!(category.title_en().as_str(), "Updated Electronics");
                assert_eq!(category.slug().as_str(), "updated-electronics");
                assert_eq!(category.description(), Some("Updated description"));

                Ok(category)
            });

        let use_case = UpdateCategoryDetails::new(Arc::new(repository));

        let input = UpdateCategoryDetailsCommand {
            id: category_id,
            title_fa: Some("الکترونیک جدید".to_string()),
            title_en: Some("Updated Electronics".to_string()),
            slug: Some("updated-electronics".to_string()),
            description: NullableField::Value("Updated description".to_string()),
        };

        let updated_category = use_case.execute(input).await.unwrap();

        assert_eq!(updated_category.title_fa().as_str(), "الکترونیک جدید");
        assert_eq!(updated_category.title_en().as_str(), "Updated Electronics");
        assert_eq!(updated_category.slug().as_str(), "updated-electronics");
        assert_eq!(updated_category.description(), Some("Updated description"));
    }

    #[tokio::test]
    async fn should_update_only_category_titles() {
        let category = create_category();
        let category_id = category.id();

        let mut repository = MockCategoryRepository::new();

        repository
            .expect_find_by_id()
            .with(eq(category_id))
            .times(1)
            .returning(move |_| Ok(Some(category.clone())));

        repository
            .expect_update_details()
            .times(1)
            .returning(|category| {
                assert_eq!(category.title_fa().as_str(), "الکترونیک جدید");
                assert_eq!(category.title_en().as_str(), "Updated Electronics");
                assert_eq!(category.slug().as_str(), "electronics");
                assert_eq!(category.description(), Some("Old description"));

                Ok(category)
            });

        let use_case = UpdateCategoryDetails::new(Arc::new(repository));

        let input = UpdateCategoryDetailsCommand {
            id: category_id,
            title_fa: Some("الکترونیک جدید".to_string()),
            title_en: Some("Updated Electronics".to_string()),
            slug: None,
            description: NullableField::Missing,
        };

        let updated = use_case.execute(input).await.unwrap();

        assert_eq!(updated.title_fa().as_str(), "الکترونیک جدید");
        assert_eq!(updated.title_en().as_str(), "Updated Electronics");
        assert_eq!(updated.slug().as_str(), "electronics");
        assert_eq!(updated.description(), Some("Old description"));
    }

    #[tokio::test]
    async fn should_update_only_category_slug() {
        let category = create_category();
        let category_id = category.id();

        let mut repository = MockCategoryRepository::new();

        repository
            .expect_find_by_id()
            .with(eq(category_id))
            .times(1)
            .returning(move |_| Ok(Some(category.clone())));

        repository
            .expect_update_details()
            .times(1)
            .returning(|category| {
                assert_eq!(category.title_en().as_str(), "Electronics");
                assert_eq!(category.slug().as_str(), "new-electronics");
                assert_eq!(category.description(), Some("Old description"));

                Ok(category)
            });

        let use_case = UpdateCategoryDetails::new(Arc::new(repository));

        let input = UpdateCategoryDetailsCommand {
            id: category_id,
            title_fa: None,
            title_en: None,
            slug: Some("new-electronics".to_string()),
            description: NullableField::Missing,
        };

        let updated = use_case.execute(input).await.unwrap();

        assert_eq!(updated.title_en().as_str(), "Electronics");
        assert_eq!(updated.slug().as_str(), "new-electronics");
    }

    #[tokio::test]
    async fn should_clear_category_description() {
        let category = create_category();
        let category_id = category.id();

        let mut repository = MockCategoryRepository::new();

        repository
            .expect_find_by_id()
            .with(eq(category_id))
            .times(1)
            .returning(move |_| Ok(Some(category.clone())));

        repository
            .expect_update_details()
            .times(1)
            .returning(|category| {
                assert_eq!(category.description(), None);
                Ok(category)
            });

        let use_case = UpdateCategoryDetails::new(Arc::new(repository));

        let input = UpdateCategoryDetailsCommand {
            id: category_id,
            title_fa: None,
            title_en: None,
            slug: None,
            description: NullableField::Null,
        };

        let updated = use_case.execute(input).await.unwrap();

        assert_eq!(updated.description(), None);
    }

    #[tokio::test]
    async fn should_preserve_category_description_when_missing() {
        let category = create_category();
        let category_id = category.id();

        let mut repository = MockCategoryRepository::new();

        repository
            .expect_find_by_id()
            .with(eq(category_id))
            .times(1)
            .returning(move |_| Ok(Some(category.clone())));

        repository
            .expect_update_details()
            .times(1)
            .returning(|category| {
                assert_eq!(category.description(), Some("Old description"));
                Ok(category)
            });

        let use_case = UpdateCategoryDetails::new(Arc::new(repository));

        let updated = use_case.execute(create_input(category_id)).await.unwrap();

        assert_eq!(updated.description(), Some("Old description"));
    }

    #[tokio::test]
    async fn should_return_category_not_found_when_category_does_not_exist() {
        let category_id = CategoryId::new();

        let mut repository = MockCategoryRepository::new();

        repository
            .expect_find_by_id()
            .with(eq(category_id))
            .times(1)
            .returning(|_| Ok(None));

        let use_case = UpdateCategoryDetails::new(Arc::new(repository));

        let result = use_case.execute(create_input(category_id)).await;

        assert!(matches!(
            result,
            Err(UpdateCategoryDetailsError::CategoryNotFound)
        ));
    }

    #[tokio::test]
    async fn should_return_unexpected_when_find_by_id_fails() {
        let category_id = CategoryId::new();

        let mut repository = MockCategoryRepository::new();

        repository
            .expect_find_by_id()
            .with(eq(category_id))
            .times(1)
            .returning(|_| {
                Err(CategoryRepositoryError::Storage(Box::new(
                    std::io::Error::other("database error"),
                )))
            });

        let use_case = UpdateCategoryDetails::new(Arc::new(repository));

        let result = use_case.execute(create_input(category_id)).await;

        assert!(matches!(
            result,
            Err(UpdateCategoryDetailsError::Unexpected(
                CategoryRepositoryError::Storage(_)
            ))
        ));
    }

    #[tokio::test]
    async fn should_return_domain_error_when_category_title_is_invalid() {
        let category = create_category();
        let category_id = category.id();

        let mut repository = MockCategoryRepository::new();

        repository
            .expect_find_by_id()
            .with(eq(category_id))
            .times(1)
            .returning(move |_| Ok(Some(category.clone())));

        let use_case = UpdateCategoryDetails::new(Arc::new(repository));

        let input = UpdateCategoryDetailsCommand {
            id: category_id,
            title_fa: Some("   ".to_string()),
            title_en: None,
            slug: None,
            description: NullableField::Missing,
        };

        let result = use_case.execute(input).await;

        assert!(matches!(result, Err(UpdateCategoryDetailsError::Domain(_))));
    }

    #[tokio::test]
    async fn should_return_duplicate_slug_when_slug_already_exists() {
        let category = create_category();
        let category_id = category.id();

        let mut repository = MockCategoryRepository::new();

        repository
            .expect_find_by_id()
            .with(eq(category_id))
            .times(1)
            .returning(move |_| Ok(Some(category.clone())));

        repository
            .expect_update_details()
            .times(1)
            .returning(|_| Err(CategoryRepositoryError::Duplicate));

        let use_case = UpdateCategoryDetails::new(Arc::new(repository));

        let input = UpdateCategoryDetailsCommand {
            id: category_id,
            title_fa: None,
            title_en: None,
            slug: Some("new-electronics".to_string()),
            description: NullableField::Missing,
        };

        let result = use_case.execute(input).await;

        assert!(matches!(
            result,
            Err(UpdateCategoryDetailsError::DuplicateSlug)
        ));
    }

    #[tokio::test]
    async fn should_return_category_not_found_when_category_disappears_before_update() {
        let category = create_category();
        let category_id = category.id();

        let mut repository = MockCategoryRepository::new();

        repository
            .expect_find_by_id()
            .with(eq(category_id))
            .times(1)
            .returning(move |_| Ok(Some(category.clone())));

        repository
            .expect_update_details()
            .times(1)
            .returning(|_| Err(CategoryRepositoryError::NotFound));

        let use_case = UpdateCategoryDetails::new(Arc::new(repository));

        let result = use_case.execute(create_input(category_id)).await;

        assert!(matches!(
            result,
            Err(UpdateCategoryDetailsError::CategoryNotFound)
        ));
    }

    #[tokio::test]
    async fn should_return_unexpected_when_update_details_fails() {
        let category = create_category();
        let category_id = category.id();

        let mut repository = MockCategoryRepository::new();

        repository
            .expect_find_by_id()
            .with(eq(category_id))
            .times(1)
            .returning(move |_| Ok(Some(category.clone())));

        repository.expect_update_details().times(1).returning(|_| {
            Err(CategoryRepositoryError::Storage(Box::new(
                std::io::Error::other("database error"),
            )))
        });

        let use_case = UpdateCategoryDetails::new(Arc::new(repository));

        let result = use_case.execute(create_input(category_id)).await;

        assert!(matches!(
            result,
            Err(UpdateCategoryDetailsError::Unexpected(
                CategoryRepositoryError::Storage(_)
            ))
        ));
    }
}

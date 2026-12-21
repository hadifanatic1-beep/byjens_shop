use std::error::Error;

use byjens_shop::features::category::{
    application::{CategoryRepositoryError, ports::CategoryRepository},
    domain::{Category, CategoryId},
    infrastructure::persistence::PostgresCategoryRepository,
};
use uuid::Uuid;

type TestResult<T> = Result<T, Box<dyn Error + Send + Sync>>;

pub struct CategoryFixtures<'a> {
    repository: &'a PostgresCategoryRepository,
    created_ids: Vec<CategoryId>,
}

impl<'a> CategoryFixtures<'a> {
    pub fn new(repository: &'a PostgresCategoryRepository) -> Self {
        Self {
            repository,
            created_ids: Vec::new(),
        }
    }

    pub async fn create_category(&mut self, parent_id: Option<CategoryId>) -> TestResult<Category> {
        let unique_id = Uuid::new_v4().simple().to_string();

        let draft = Category::pre_build(
            format!("دسته آزمایشی {unique_id}"),
            format!("Test Category {unique_id}"),
            format!("test-category-{unique_id}"),
            Some("Category created for integration testing".to_string()),
            parent_id,
        )?;

        let created = self.repository.create(draft).await?;
        self.created_ids.push(created.id());
        Ok(created)
    }

    pub async fn cleanup(self) -> TestResult<()> {
        for category_id in self.created_ids.into_iter().rev() {
            match self.repository.delete(category_id).await {
                Ok(()) | Err(CategoryRepositoryError::NotFound) => {}
                Err(error) => return Err(error.into()),
            }
        }

        Ok(())
    }
}

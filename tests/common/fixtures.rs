use std::error::Error;

use chrono::Utc;
use diesel::{prelude::*, sql_query, sql_types};
use diesel_async::RunQueryDsl;
use uuid::Uuid;

use byjens_shop::{
    features::{
        attribute::{
            application::ports::AttributeRepository,
            domain::{
                Attribute, AttributeCode, AttributeDataType, AttributeId, AttributeOptionCode,
                AttributeOptionId, AttributeOptionTitleEn, AttributeOptionTitleFa,
                AttributeTitleEn, AttributeTitleFa,
            },
            infrastructure::persistence::PostgresAttributeRepository,
        },
        category::{
            application::{CategoryRepositoryError, ports::CategoryRepository},
            domain::{Category, CategoryId},
            infrastructure::persistence::PostgresCategoryRepository,
        },
        product::{
            application::ports::{ProductRepository, ProductRepositoryError},
            domain::{Product, ProductAttributeValue, ProductId},
            infrastructure::persistence::PostgresProductRepository,
        },
    },
    shared::database::DbPool,
};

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

pub struct ProductFixtures<'a> {
    product_repository: &'a PostgresProductRepository,
    attribute_repository: &'a PostgresAttributeRepository,
    pool: DbPool,
    created_product_ids: Vec<ProductId>,
    created_attribute_ids: Vec<AttributeId>,
}

impl<'a> ProductFixtures<'a> {
    pub fn new(
        product_repository: &'a PostgresProductRepository,
        attribute_repository: &'a PostgresAttributeRepository,
        pool: DbPool,
    ) -> Self {
        Self {
            product_repository,
            attribute_repository,
            pool,
            created_product_ids: Vec::new(),
            created_attribute_ids: Vec::new(),
        }
    }

    pub async fn create_product(&mut self) -> TestResult<Product> {
        self.create_product_with_values(Vec::new()).await
    }

    pub async fn create_product_with_values(
        &mut self,
        attribute_values: Vec<ProductAttributeValue>,
    ) -> TestResult<Product> {
        let unique_id = Uuid::new_v4().simple().to_string();

        let mut product = Product::create(
            ProductId::new(),
            format!("محصول آزمایشی {unique_id}"),
            format!("Test Product {unique_id}"),
            format!("test-product-{unique_id}"),
            Some("Product created for integration testing".to_string()),
            Utc::now(),
        )?;

        for value in attribute_values {
            product.add_attribute_value(value)?;
        }

        self.product_repository.insert(product.clone()).await?;
        self.created_product_ids.push(product.id());

        // Reload so the returned aggregate carries the timestamps exactly
        // as stored (PostgreSQL rounds timestamptz to microseconds, and
        // repository updates use updated_at for optimistic locking).
        let loaded = self
            .product_repository
            .find_by_id(product.id())
            .await?
            .ok_or("Product should exist after insert")?;

        Ok(loaded)
    }

    pub async fn create_text_attribute(&mut self) -> TestResult<Attribute> {
        let unique_id = Uuid::new_v4().simple().to_string();
        let now = Utc::now();

        let mut attribute = Attribute::create(
            AttributeId::new(),
            AttributeCode::new(format!("test-attr-{unique_id}"))?,
            AttributeTitleFa::new("گارانتی")?,
            AttributeTitleEn::new("Warranty")?,
            None,
            AttributeDataType::Text,
            None,
            now,
        )?;

        attribute.activate(now)?;

        self.attribute_repository.insert(attribute.clone()).await?;
        self.created_attribute_ids.push(attribute.id());

        Ok(attribute)
    }

    pub async fn create_select_attribute(&mut self) -> TestResult<(Attribute, AttributeOptionId)> {
        let unique_id = Uuid::new_v4().simple().to_string();
        let now = Utc::now();
        let option_id = AttributeOptionId::new();

        let mut attribute = Attribute::create(
            AttributeId::new(),
            AttributeCode::new(format!("test-attr-{unique_id}"))?,
            AttributeTitleFa::new("رنگ")?,
            AttributeTitleEn::new("Color")?,
            None,
            AttributeDataType::Select,
            None,
            now,
        )?;

        attribute.add_option(
            option_id,
            AttributeOptionCode::new("red")?,
            AttributeOptionTitleFa::new("قرمز")?,
            AttributeOptionTitleEn::new("Red")?,
            now,
        )?;

        attribute.activate(now)?;

        self.attribute_repository.insert(attribute.clone()).await?;
        self.created_attribute_ids.push(attribute.id());

        Ok((attribute, option_id))
    }

    pub async fn cleanup(self) -> TestResult<()> {
        for product_id in &self.created_product_ids {
            match self.product_repository.delete(*product_id).await {
                Ok(()) | Err(ProductRepositoryError::NotFound) => {}
                Err(error) => return Err(error.into()),
            }
        }

        // Attributes cannot be deleted through the application layer, so
        // remove the fixture rows directly (options first, because of the
        // RESTRICT foreign key from attribute_options to attributes).
        if !self.created_attribute_ids.is_empty() {
            let mut connection = self.pool.get().await?;

            for attribute_id in &self.created_attribute_ids {
                sql_query("DELETE FROM attribute_options WHERE attribute_id = $1")
                    .bind::<sql_types::Uuid, _>(attribute_id.value())
                    .execute(&mut connection)
                    .await?;

                sql_query("DELETE FROM attributes WHERE id = $1")
                    .bind::<sql_types::Uuid, _>(attribute_id.value())
                    .execute(&mut connection)
                    .await?;
            }
        }

        Ok(())
    }
}

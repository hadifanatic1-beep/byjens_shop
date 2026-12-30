use std::error::Error;

use chrono::Utc;
use diesel::{sql_query, sql_types};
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
        product_type::{
            application::ports::{AxisConfigRepository, ProductTypeRepository},
            domain::{
                ProductType, ProductTypeCode, ProductTypeId, ProductTypeTitleEn, ProductTypeTitleFa,
            },
            infrastructure::persistence::{
                PostgresAxisConfigRepository, PostgresProductTypeRepository,
            },
        },
    },
    shared::{database::DbPool, kernel::ProductTypeAxisConfigVersionId},
};

type TestResult<T> = Result<T, Box<dyn Error + Send + Sync>>;

/// Removes axis configuration history (the current pointer, axes
/// rows, and version rows) of the given product types so test
/// cleanup can delete the product types themselves.
///
/// Sealed history is immutable by design: the Phase B triggers
/// reject deletes, so they are disabled for the duration of the
/// deletes and always re-enabled afterwards. The current pointer is
/// cleared first because its FK restricts deleting the referenced
/// version; products referencing versions must already be deleted
/// (callers delete products before calling this).
#[allow(dead_code)]
pub async fn purge_product_type_axis_history(
    connection: &mut diesel_async::AsyncPgConnection,
    product_type_ids: &[ProductTypeId],
) -> TestResult<()> {
    if product_type_ids.is_empty() {
        return Ok(());
    }

    sql_query(
        "ALTER TABLE product_type_axis_config_versions \
         DISABLE TRIGGER trg_product_type_axis_config_versions_immutable",
    )
    .execute(connection)
    .await?;
    sql_query(
        "ALTER TABLE product_type_axis_config_version_axes \
         DISABLE TRIGGER trg_product_type_axis_config_version_axes_immutable_if_sealed",
    )
    .execute(connection)
    .await?;

    let cleanup_result: TestResult<()> = async {
        for product_type_id in product_type_ids {
            sql_query(
                "UPDATE product_types SET current_axis_config_version_id = NULL WHERE id = $1",
            )
            .bind::<sql_types::Uuid, _>(product_type_id.value())
            .execute(connection)
            .await?;

            sql_query(
                "DELETE FROM product_type_axis_config_version_axes WHERE product_type_id = $1",
            )
            .bind::<sql_types::Uuid, _>(product_type_id.value())
            .execute(connection)
            .await?;

            sql_query("DELETE FROM product_type_axis_config_versions WHERE product_type_id = $1")
                .bind::<sql_types::Uuid, _>(product_type_id.value())
                .execute(connection)
                .await?;
        }

        Ok(())
    }
    .await;

    sql_query(
        "ALTER TABLE product_type_axis_config_versions \
         ENABLE TRIGGER trg_product_type_axis_config_versions_immutable",
    )
    .execute(connection)
    .await?;
    sql_query(
        "ALTER TABLE product_type_axis_config_version_axes \
         ENABLE TRIGGER trg_product_type_axis_config_version_axes_immutable_if_sealed",
    )
    .execute(connection)
    .await?;

    cleanup_result
}

// This module is shared by every integration-test binary, but each binary
// only exercises one feature — so fixtures for the other features are
// unused in most binaries. The `allow(dead_code)` below keeps clippy
// quiet about that without hiding real dead code in the tests themselves.
#[allow(dead_code)]
pub struct CategoryFixtures<'a> {
    repository: &'a PostgresCategoryRepository,
    created_ids: Vec<CategoryId>,
}

#[allow(dead_code)]
impl<'a> CategoryFixtures<'a> {
    pub fn new(repository: &'a PostgresCategoryRepository) -> Self {
        Self {
            repository,
            created_ids: Vec::new(),
        }
    }

    pub async fn create_category(&mut self, parent_id: Option<CategoryId>) -> TestResult<Category> {
        let unique_id = Uuid::new_v4().simple().to_string();

        let draft = Category::create(
            format!("دسته آزمایشی {unique_id}"),
            format!("Test Category {unique_id}"),
            format!("test-category-{unique_id}"),
            Some("Category created for integration testing".to_string()),
            0,
            parent_id,
            None,
        )?;

        let created = self.repository.insert(draft).await?;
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

#[allow(dead_code)]
pub struct ProductFixtures<'a> {
    product_repository: &'a PostgresProductRepository,
    attribute_repository: &'a PostgresAttributeRepository,
    pool: DbPool,
    created_product_ids: Vec<ProductId>,
    created_attribute_ids: Vec<AttributeId>,
    created_product_type_ids: Vec<ProductTypeId>,
}

#[allow(dead_code)]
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
            created_product_type_ids: Vec::new(),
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

        let attribute_ids: Vec<AttributeId> = attribute_values
            .iter()
            .map(|value| value.attribute_id())
            .collect();
        let product_type_id = self.create_active_product_type(&attribute_ids).await?;
        let axis_config_version_id = self.publish_axis_config_version(product_type_id).await?;

        let mut product = Product::create(
            ProductId::new(),
            format!("محصول آزمایشی {unique_id}"),
            format!("Test Product {unique_id}"),
            format!("test-product-{unique_id}"),
            Some("Product created for integration testing".to_string()),
            product_type_id,
            axis_config_version_id,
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

    /// Creates an active product type with the given attributes
    /// linked, so fixture products can carry values for them.
    pub async fn create_active_product_type(
        &mut self,
        attribute_ids: &[AttributeId],
    ) -> TestResult<ProductTypeId> {
        let product_type_repository = PostgresProductTypeRepository::new(self.pool.clone());
        let unique_id = Uuid::new_v4().simple().to_string();
        let now = Utc::now();

        let product_type = ProductType::create(
            ProductTypeId::new(),
            ProductTypeCode::new(format!("test-type-{unique_id}"))?,
            ProductTypeTitleFa::new("نوع آزمایشی")?,
            ProductTypeTitleEn::new("Test Type")?,
            None,
            now,
        )?;

        let product_type_id = product_type.id();

        product_type_repository.insert(product_type).await?;
        self.created_product_type_ids.push(product_type_id);

        let mut product_type = product_type_repository
            .find_by_id(product_type_id)
            .await?
            .ok_or("Product type should exist after insert")?;

        let expected_updated_at = product_type.updated_at();
        product_type.activate(Utc::now())?;
        product_type_repository
            .update(product_type, expected_updated_at)
            .await?;

        for attribute_id in attribute_ids {
            product_type_repository
                .attach_attribute(product_type_id, *attribute_id, false, false)
                .await?;
        }

        Ok(product_type_id)
    }

    pub async fn create_product_type_id(&mut self) -> TestResult<ProductTypeId> {
        self.create_active_product_type(&[]).await
    }

    /// Creates and publishes (seals) an empty axis configuration
    /// version for a product type, returning the version id that new
    /// products of that type bind to.
    pub async fn publish_axis_config_version(
        &self,
        product_type_id: ProductTypeId,
    ) -> TestResult<ProductTypeAxisConfigVersionId> {
        let axis_config_repository = PostgresAxisConfigRepository::new(self.pool.clone());
        let draft = axis_config_repository
            .create_draft(product_type_id, Utc::now())
            .await?;
        let sealed = axis_config_repository
            .seal_and_publish(product_type_id, draft.id(), Utc::now())
            .await?;

        Ok(sealed.id())
    }

    pub async fn cleanup(self) -> TestResult<()> {
        for product_id in &self.created_product_ids {
            match self.product_repository.delete(*product_id).await {
                Ok(()) | Err(ProductRepositoryError::NotFound) => {}
                Err(error) => return Err(error.into()),
            }
        }

        // Product types created for the fixture products. Linked
        // attribute rows are removed by the CASCADE foreign key, and
        // the products referencing each type are already deleted.
        // Axis configuration history is immutable by design
        // (Phase B triggers reject deletes), so it is removed the
        // same way ProductTypeFixtures::cleanup does: disable the
        // triggers for the duration of the deletes, clear the
        // current pointer first (its FK restricts deleting the
        // referenced version), axes before versions, and re-enable
        // the triggers afterwards.
        if !self.created_product_type_ids.is_empty() {
            let mut connection = self.pool.get().await?;

            purge_product_type_axis_history(&mut connection, &self.created_product_type_ids)
                .await?;

            for product_type_id in &self.created_product_type_ids {
                sql_query("DELETE FROM product_types WHERE id = $1")
                    .bind::<sql_types::Uuid, _>(product_type_id.value())
                    .execute(&mut connection)
                    .await?;
            }
        }

        // Attributes cannot be deleted through the application layer, so
        // remove the fixture rows directly.
        delete_attribute_rows(&self.pool, &self.created_attribute_ids).await?;

        Ok(())
    }
}

#[allow(dead_code)]
async fn delete_attribute_rows(pool: &DbPool, attribute_ids: &[AttributeId]) -> TestResult<()> {
    if attribute_ids.is_empty() {
        return Ok(());
    }

    let mut connection = pool.get().await?;

    // Options first, because of the RESTRICT foreign key from
    // attribute_options to attributes.
    for attribute_id in attribute_ids {
        sql_query("DELETE FROM attribute_options WHERE attribute_id = $1")
            .bind::<sql_types::Uuid, _>(attribute_id.value())
            .execute(&mut connection)
            .await?;

        sql_query("DELETE FROM attributes WHERE id = $1")
            .bind::<sql_types::Uuid, _>(attribute_id.value())
            .execute(&mut connection)
            .await?;
    }

    Ok(())
}

#[allow(dead_code)]
pub struct AttributeFixtures<'a> {
    repository: &'a PostgresAttributeRepository,
    pool: DbPool,
    created_ids: Vec<AttributeId>,
}

#[allow(dead_code)]
impl<'a> AttributeFixtures<'a> {
    pub fn new(repository: &'a PostgresAttributeRepository, pool: DbPool) -> Self {
        Self {
            repository,
            pool,
            created_ids: Vec::new(),
        }
    }

    pub async fn create_attribute(&mut self) -> TestResult<Attribute> {
        let unique_id = Uuid::new_v4().simple().to_string();
        let now = Utc::now();

        let attribute = Attribute::create(
            AttributeId::new(),
            AttributeCode::new(format!("test-attr-{unique_id}"))?,
            AttributeTitleFa::new("گارانتی")?,
            AttributeTitleEn::new("Warranty")?,
            None,
            AttributeDataType::Text,
            None,
            now,
        )?;

        self.repository.insert(attribute.clone()).await?;
        self.created_ids.push(attribute.id());

        Ok(attribute)
    }

    pub async fn create_active_text_attribute(&mut self) -> TestResult<Attribute> {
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

        self.repository.insert(attribute.clone()).await?;
        self.created_ids.push(attribute.id());

        Ok(attribute)
    }

    pub async fn create_active_select_attribute(
        &mut self,
    ) -> TestResult<(Attribute, Vec<AttributeOptionId>)> {
        let unique_id = Uuid::new_v4().simple().to_string();
        let now = Utc::now();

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

        let option_specs = [
            ("red", "قرمز", "Red"),
            ("green", "سبز", "Green"),
            ("blue", "آبی", "Blue"),
        ];
        let mut option_ids = Vec::new();

        for (code, title_fa, title_en) in option_specs {
            let option_id = AttributeOptionId::new();

            attribute.add_option(
                option_id,
                AttributeOptionCode::new(code)?,
                AttributeOptionTitleFa::new(title_fa)?,
                AttributeOptionTitleEn::new(title_en)?,
                now,
            )?;

            option_ids.push(option_id);
        }

        attribute.activate(now)?;

        self.repository.insert(attribute.clone()).await?;
        self.created_ids.push(attribute.id());

        Ok((attribute, option_ids))
    }

    pub async fn cleanup(self) -> TestResult<()> {
        delete_attribute_rows(&self.pool, &self.created_ids).await
    }
}

#[allow(dead_code)]
pub struct ProductTypeFixtures<'a> {
    repository: &'a PostgresProductTypeRepository,
    pool: DbPool,
    created_ids: Vec<ProductTypeId>,
}

#[allow(dead_code)]
impl<'a> ProductTypeFixtures<'a> {
    pub fn new(repository: &'a PostgresProductTypeRepository, pool: DbPool) -> Self {
        Self {
            repository,
            pool,
            created_ids: Vec::new(),
        }
    }

    pub async fn create_product_type(&mut self) -> TestResult<ProductType> {
        let unique_id = Uuid::new_v4().simple().to_string();
        let now = Utc::now();

        let product_type = ProductType::create(
            ProductTypeId::new(),
            ProductTypeCode::new(format!("test-type-{unique_id}"))?,
            ProductTypeTitleFa::new("نوع آزمایشی")?,
            ProductTypeTitleEn::new("Smartphone")?,
            None,
            now,
        )?;

        self.repository.insert(product_type.clone()).await?;
        self.created_ids.push(product_type.id());

        Ok(product_type)
    }

    pub async fn create_active_product_type(&mut self) -> TestResult<ProductType> {
        let product_type = self.create_product_type().await?;

        // Reload so the returned aggregate carries the timestamps exactly
        // as stored (PostgreSQL rounds timestamptz to microseconds).
        let mut product_type = self
            .repository
            .find_by_id(product_type.id())
            .await?
            .ok_or("Product type should exist after insert")?;

        let expected_updated_at = product_type.updated_at();
        product_type.activate(Utc::now())?;

        let activated = self
            .repository
            .update(product_type, expected_updated_at)
            .await?;

        Ok(activated)
    }

    /// Creates and publishes (seals) an empty axis configuration
    /// version for a product type, returning the version id that new
    /// products of that type bind to.
    pub async fn publish_axis_config_version(
        &self,
        product_type_id: ProductTypeId,
    ) -> TestResult<ProductTypeAxisConfigVersionId> {
        let axis_config_repository = PostgresAxisConfigRepository::new(self.pool.clone());
        let draft = axis_config_repository
            .create_draft(product_type_id, Utc::now())
            .await?;
        let sealed = axis_config_repository
            .seal_and_publish(product_type_id, draft.id(), Utc::now())
            .await?;

        Ok(sealed.id())
    }

    pub async fn cleanup(self) -> TestResult<()> {
        let mut connection = self.pool.get().await?;

        // Sealed axis configuration history is immutable by
        // design (triggers reject deletes), so test cleanup
        // disables those triggers for the duration of the deletes
        // and always re-enables them afterwards (shared helper).
        // Axis history goes first, then links, following the
        // RESTRICT foreign keys.
        sql_query(
            "ALTER TABLE product_type_axis_config_versions \
             DISABLE TRIGGER trg_product_type_axis_config_versions_immutable",
        )
        .execute(&mut connection)
        .await?;
        sql_query(
            "ALTER TABLE product_type_axis_config_version_axes \
             DISABLE TRIGGER trg_product_type_axis_config_version_axes_immutable_if_sealed",
        )
        .execute(&mut connection)
        .await?;

        let cleanup_result: TestResult<()> = async {
            for product_type_id in &self.created_ids {
                sql_query(
                    "UPDATE product_types \
                     SET current_axis_config_version_id = NULL WHERE id = $1",
                )
                .bind::<sql_types::Uuid, _>(product_type_id.value())
                .execute(&mut connection)
                .await?;

                sql_query(
                    "DELETE FROM product_type_axis_config_version_axes \
                     WHERE product_type_id = $1",
                )
                .bind::<sql_types::Uuid, _>(product_type_id.value())
                .execute(&mut connection)
                .await?;

                sql_query(
                    "DELETE FROM product_type_axis_config_versions \
                     WHERE product_type_id = $1",
                )
                .bind::<sql_types::Uuid, _>(product_type_id.value())
                .execute(&mut connection)
                .await?;

                sql_query("DELETE FROM product_type_attributes WHERE product_type_id = $1")
                    .bind::<sql_types::Uuid, _>(product_type_id.value())
                    .execute(&mut connection)
                    .await?;

                sql_query("DELETE FROM product_types WHERE id = $1")
                    .bind::<sql_types::Uuid, _>(product_type_id.value())
                    .execute(&mut connection)
                    .await?;
            }

            Ok(())
        }
        .await;

        sql_query(
            "ALTER TABLE product_type_axis_config_versions \
             ENABLE TRIGGER trg_product_type_axis_config_versions_immutable",
        )
        .execute(&mut connection)
        .await?;
        sql_query(
            "ALTER TABLE product_type_axis_config_version_axes \
             ENABLE TRIGGER trg_product_type_axis_config_version_axes_immutable_if_sealed",
        )
        .execute(&mut connection)
        .await?;

        cleanup_result
    }
}

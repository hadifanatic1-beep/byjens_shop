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
        product::{
            application::ports::ProductRepository,
            domain::{
                Product, ProductAttributeValue, ProductId, ProductVariant, ProductVariantId,
                VariantAttributeOption,
            },
            infrastructure::persistence::{
                PostgresProductRepository, PostgresProductVariantRepository,
            },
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
    shared::database::DbPool,
};

type TestResult<T> = Result<T, Box<dyn Error + Send + Sync>>;

/// Shared setup for variant repository tests: builds the repos and
/// adapters over one pool and creates types/products/attributes
/// with tracked ids for cleanup (tests share one database).
pub struct VariantWorld {
    pool: DbPool,
    attribute_repository: PostgresAttributeRepository,
    pub product_repository: PostgresProductRepository,
    pub product_type_repository: PostgresProductTypeRepository,
    created_product_ids: Vec<ProductId>,
    created_product_type_ids: Vec<ProductTypeId>,
    created_attribute_ids: Vec<AttributeId>,
}

impl VariantWorld {
    pub fn new(pool: DbPool) -> Self {
        Self {
            pool: pool.clone(),
            attribute_repository: PostgresAttributeRepository::new(pool.clone()),
            product_repository: PostgresProductRepository::new(pool.clone()),
            product_type_repository: PostgresProductTypeRepository::new(pool.clone()),
            created_product_ids: Vec::new(),
            created_product_type_ids: Vec::new(),
            created_attribute_ids: Vec::new(),
        }
    }

    pub fn variant_repository(&self) -> PostgresProductVariantRepository {
        PostgresProductVariantRepository::new(self.pool.clone())
    }

    /// Seals and publishes an empty axis configuration version for
    /// the product type and returns its id.
    pub async fn publish_axis_config_version(
        &self,
        product_type_id: ProductTypeId,
    ) -> TestResult<byjens_shop::shared::kernel::ProductTypeAxisConfigVersionId> {
        let axis_config_repository = PostgresAxisConfigRepository::new(self.pool.clone());
        let draft = axis_config_repository
            .create_draft(product_type_id, Utc::now())
            .await?;
        let sealed = axis_config_repository
            .seal_and_publish(product_type_id, draft.id(), Utc::now())
            .await?;

        Ok(sealed.id())
    }

    /// Creates an active select attribute with three options
    /// (red/green/blue) and returns it with the option ids.
    pub async fn create_select_attribute(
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

        let mut option_ids = Vec::new();

        for (code, title_fa, title_en) in [
            ("red", "قرمز", "Red"),
            ("green", "سبز", "Green"),
            ("blue", "آبی", "Blue"),
        ] {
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

        self.attribute_repository.insert(attribute.clone()).await?;
        self.created_attribute_ids.push(attribute.id());

        Ok((attribute, option_ids))
    }

    /// Creates a product type linked to the given axis attributes
    /// (and optionally extra non-axis attributes). `activate`
    /// controls Draft vs Active; archive afterwards via
    /// `archive_product_type`.
    pub async fn create_product_type(
        &mut self,
        axis_attribute_ids: &[AttributeId],
        other_attribute_ids: &[AttributeId],
        activate: bool,
    ) -> TestResult<ProductType> {
        let unique_id = Uuid::new_v4().simple().to_string();
        let now = Utc::now();

        let mut product_type = ProductType::create(
            ProductTypeId::new(),
            ProductTypeCode::new(format!("test-type-{unique_id}"))?,
            ProductTypeTitleFa::new("نوع آزمایشی")?,
            ProductTypeTitleEn::new("Smartphone")?,
            None,
            now,
        )?;

        if activate {
            product_type.activate(now)?;
        }

        self.product_type_repository
            .insert(product_type.clone())
            .await?;
        self.created_product_type_ids.push(product_type.id());

        for attribute_id in axis_attribute_ids {
            self.product_type_repository
                .attach_attribute(product_type.id(), *attribute_id, false, true)
                .await?;
        }

        for attribute_id in other_attribute_ids {
            self.product_type_repository
                .attach_attribute(product_type.id(), *attribute_id, false, false)
                .await?;
        }

        Ok(product_type)
    }

    pub async fn archive_product_type(&self, product_type_id: ProductTypeId) -> TestResult<()> {
        let mut product_type = self
            .product_type_repository
            .find_by_id(product_type_id)
            .await?
            .ok_or("product type should exist")?;

        let expected_updated_at = product_type.updated_at();
        product_type.archive(Utc::now())?;

        self.product_type_repository
            .update(product_type, expected_updated_at)
            .await?;

        Ok(())
    }

    pub async fn create_product(
        &mut self,
        product_type_id: ProductTypeId,
        axis_value: Option<(AttributeId, AttributeOptionId)>,
    ) -> TestResult<Product> {
        let unique_id = Uuid::new_v4().simple().to_string();
        let axis_config_version_id = self.publish_axis_config_version(product_type_id).await?;

        let mut product = Product::create(
            ProductId::new(),
            format!("محصول آزمایشی {unique_id}"),
            format!("Test Product {unique_id}"),
            format!("test-product-{unique_id}"),
            Some("Product created for variant tests".to_string()),
            product_type_id,
            axis_config_version_id,
            Utc::now(),
        )?;

        if let Some((attribute_id, option_id)) = axis_value {
            product
                .add_attribute_value(ProductAttributeValue::with_option(attribute_id, option_id))?;
        }

        self.product_repository.insert(product.clone()).await?;
        self.created_product_ids.push(product.id());

        let stored = self
            .product_repository
            .find_by_id(product.id())
            .await?
            .ok_or("product should exist after insert")?;

        Ok(stored)
    }

    pub fn variant(
        product_id: ProductId,
        options: Vec<(AttributeId, AttributeOptionId)>,
        sku: Option<String>,
        price_minor: i64,
        stock_quantity: i64,
    ) -> TestResult<ProductVariant> {
        Ok(ProductVariant::create(
            ProductVariantId::new(),
            product_id,
            sku,
            price_minor,
            stock_quantity,
            options
                .into_iter()
                .map(|(attribute_id, option_id)| VariantAttributeOption {
                    attribute_id,
                    option_id,
                })
                .collect(),
            Utc::now(),
        )?)
    }

    pub async fn cleanup(self) -> TestResult<()> {
        // Raw deletes bypass the product stock guard on purpose:
        // cleanup must remove fixtures regardless of the stock a
        // test deliberately left behind. The CASCADE foreign keys
        // remove variants, their options, attribute values,
        // category links, and images.
        let mut connection = self.pool.get().await?;

        for product_id in &self.created_product_ids {
            sql_query("DELETE FROM products WHERE id = $1")
                .bind::<sql_types::Uuid, _>(product_id.value())
                .execute(&mut connection)
                .await?;
        }

        crate::common::fixtures::purge_product_type_axis_history(
            &mut connection,
            &self.created_product_type_ids,
        )
        .await?;

        for product_type_id in &self.created_product_type_ids {
            sql_query("DELETE FROM product_types WHERE id = $1")
                .bind::<sql_types::Uuid, _>(product_type_id.value())
                .execute(&mut connection)
                .await?;
        }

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

        Ok(())
    }
}

use std::error::Error;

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
            application::ports::{
                ProductRepository, ProductRepositoryError, ProductVariantRepository,
                ProductVariantRepositoryError,
            },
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
    shared::{database::DbPool, kernel::ProductTypeAxisConfigVersionId},
};
use chrono::Utc;
use diesel::{sql_query, sql_types};
use diesel_async::RunQueryDsl;
use uuid::Uuid;

use crate::common::{database, fixtures::ProductFixtures};

type TestResult<T> = Result<T, Box<dyn Error + Send + Sync>>;

#[tokio::test]
async fn should_delete_product_with_its_attribute_values() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let product_repository = PostgresProductRepository::new(pool.clone());
    let attribute_repository = PostgresAttributeRepository::new(pool.clone());

    let mut fixtures = ProductFixtures::new(&product_repository, &attribute_repository, pool);

    let text_attribute = fixtures
        .create_text_attribute()
        .await
        .expect("Failed to create text attribute");

    let product = fixtures
        .create_product_with_values(vec![
            ProductAttributeValue::with_value(text_attribute.id(), "18 months warranty")
                .expect("Invalid text attribute value"),
        ])
        .await
        .expect("Failed to create product");

    let product_id = product.id();

    product_repository
        .delete(product_id)
        .await
        .expect("Failed to delete product");

    let result = product_repository
        .find_by_id(product_id)
        .await
        .expect("Failed to find product");

    assert!(result.is_none(), "Product should not exist after deletion");

    fixtures
        .cleanup()
        .await
        .expect("Failed to cleanup test products");
}

#[tokio::test]
async fn should_return_not_found_when_deleting_nonexistent_product() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let product_repository = PostgresProductRepository::new(pool);

    let result = product_repository.delete(ProductId::new()).await;

    assert!(matches!(result, Err(ProductRepositoryError::NotFound)));
}

/// Minimal world for the stock-guard deletion tests: tracked
/// creations over one pool, with raw-SQL cleanup that bypasses the
/// guard on purpose (cleanup must remove fixtures regardless of
/// the stock a test deliberately left behind).
struct StockWorld {
    pool: DbPool,
    product_repository: PostgresProductRepository,
    attribute_repository: PostgresAttributeRepository,
    product_type_repository: PostgresProductTypeRepository,
    created_product_ids: Vec<ProductId>,
    created_product_type_ids: Vec<ProductTypeId>,
    created_attribute_ids: Vec<AttributeId>,
}

impl StockWorld {
    fn new(pool: DbPool) -> Self {
        Self {
            pool: pool.clone(),
            product_repository: PostgresProductRepository::new(pool.clone()),
            attribute_repository: PostgresAttributeRepository::new(pool.clone()),
            product_type_repository: PostgresProductTypeRepository::new(pool.clone()),
            created_product_ids: Vec::new(),
            created_product_type_ids: Vec::new(),
            created_attribute_ids: Vec::new(),
        }
    }

    fn variant_repository(&self) -> PostgresProductVariantRepository {
        PostgresProductVariantRepository::new(self.pool.clone())
    }

    async fn create_select_attribute(&mut self) -> TestResult<(Attribute, Vec<AttributeOptionId>)> {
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

    async fn create_product_type_with_axis(
        &mut self,
        axis_attribute_id: AttributeId,
    ) -> TestResult<ProductTypeId> {
        let unique_id = Uuid::new_v4().simple().to_string();
        let now = Utc::now();

        let mut product_type = ProductType::create(
            ProductTypeId::new(),
            ProductTypeCode::new(format!("test-type-{unique_id}"))?,
            ProductTypeTitleFa::new("نوع آزمایشی")?,
            ProductTypeTitleEn::new("Test Type")?,
            None,
            now,
        )?;

        product_type.activate(now)?;

        self.product_type_repository
            .insert(product_type.clone())
            .await?;
        self.created_product_type_ids.push(product_type.id());

        self.product_type_repository
            .attach_attribute(product_type.id(), axis_attribute_id, false, true)
            .await?;

        Ok(product_type.id())
    }

    /// Seals and publishes an empty axis configuration version for
    /// the product type and returns its id.
    async fn publish_axis_config_version(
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

    async fn create_product(
        &mut self,
        product_type_id: ProductTypeId,
        stock_quantity: i64,
    ) -> TestResult<Product> {
        let unique_id = Uuid::new_v4().simple().to_string();
        let axis_config_version_id = self.publish_axis_config_version(product_type_id).await?;

        let mut product = Product::create(
            ProductId::new(),
            format!("محصول آزمایشی {unique_id}"),
            format!("Test Product {unique_id}"),
            format!("test-product-{unique_id}"),
            Some("Product created for deletion stock-guard tests".to_string()),
            product_type_id,
            axis_config_version_id,
            Utc::now(),
        )?;

        product.change_stock_quantity(stock_quantity)?;

        self.product_repository.insert(product.clone()).await?;
        self.created_product_ids.push(product.id());

        // Reload so the returned aggregate carries timestamps
        // exactly as stored (PostgreSQL rounds to microseconds).
        let loaded = self
            .product_repository
            .find_by_id(product.id())
            .await?
            .ok_or("Product should exist after insert")?;

        Ok(loaded)
    }

    async fn add_variant(
        &mut self,
        product_id: ProductId,
        attribute_id: AttributeId,
        option_id: AttributeOptionId,
        stock_quantity: i64,
    ) -> TestResult<ProductVariant> {
        let variant = ProductVariant::create(
            ProductVariantId::new(),
            product_id,
            None,
            100,
            stock_quantity,
            vec![VariantAttributeOption {
                attribute_id,
                option_id,
            }],
            Utc::now(),
        )?;

        self.variant_repository().insert(variant.clone()).await?;

        Ok(variant)
    }

    async fn cleanup(self) -> TestResult<()> {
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

#[tokio::test]
async fn should_reject_delete_of_simple_product_with_positive_stock() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let mut world = StockWorld::new(pool);
    let (color, _) = world.create_select_attribute().await.expect("attribute");
    let product_type_id = world
        .create_product_type_with_axis(color.id())
        .await
        .expect("product type");
    let product = world
        .create_product(product_type_id, 5)
        .await
        .expect("product");

    let result = world.product_repository.delete(product.id()).await;

    assert!(
        matches!(result, Err(ProductRepositoryError::ProductHasStock)),
        "expected ProductHasStock, got {result:?}"
    );

    let stored = world
        .product_repository
        .find_by_id(product.id())
        .await
        .expect("reload product")
        .expect("rejected deletion must leave the product untouched");

    assert_eq!(stored.stock_quantity(), 5);

    world.cleanup().await.expect("cleanup");
}

#[tokio::test]
async fn should_delete_simple_product_with_zero_stock() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let mut world = StockWorld::new(pool);
    let (color, _) = world.create_select_attribute().await.expect("attribute");
    let product_type_id = world
        .create_product_type_with_axis(color.id())
        .await
        .expect("product type");
    let product = world
        .create_product(product_type_id, 0)
        .await
        .expect("product");

    world
        .product_repository
        .delete(product.id())
        .await
        .expect("delete zero-stock product");

    assert!(
        world
            .product_repository
            .find_by_id(product.id())
            .await
            .expect("reload product")
            .is_none(),
        "product should not exist after deletion"
    );

    world.cleanup().await.expect("cleanup");
}

#[tokio::test]
async fn should_reject_delete_of_variable_product_with_positive_variant_stock() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let mut world = StockWorld::new(pool);
    let (color, options) = world.create_select_attribute().await.expect("attribute");
    let product_type_id = world
        .create_product_type_with_axis(color.id())
        .await
        .expect("product type");
    let product = world
        .create_product(product_type_id, 0)
        .await
        .expect("product");
    let variant = world
        .add_variant(product.id(), color.id(), options[0], 3)
        .await
        .expect("variant");

    let result = world.product_repository.delete(product.id()).await;

    assert!(
        matches!(result, Err(ProductRepositoryError::ProductHasStock)),
        "expected ProductHasStock, got {result:?}"
    );

    assert!(
        world
            .product_repository
            .find_by_id(product.id())
            .await
            .expect("reload product")
            .is_some(),
        "rejected deletion must leave the product untouched"
    );

    let stored_variant = world
        .variant_repository()
        .find_by_id(product.id(), variant.id())
        .await
        .expect("reload variant")
        .expect("rejected deletion must leave the variant untouched");

    assert_eq!(stored_variant.stock_quantity(), 3);

    world.cleanup().await.expect("cleanup");
}

#[tokio::test]
async fn should_delete_variable_product_when_all_variant_stock_is_zero() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let mut world = StockWorld::new(pool);
    let (color, options) = world.create_select_attribute().await.expect("attribute");
    let product_type_id = world
        .create_product_type_with_axis(color.id())
        .await
        .expect("product type");
    let product = world
        .create_product(product_type_id, 0)
        .await
        .expect("product");

    let first = world
        .add_variant(product.id(), color.id(), options[0], 0)
        .await
        .expect("first variant");
    let second = world
        .add_variant(product.id(), color.id(), options[1], 0)
        .await
        .expect("second variant");

    world
        .product_repository
        .delete(product.id())
        .await
        .expect("delete product with zero-stock variants");

    assert!(
        world
            .product_repository
            .find_by_id(product.id())
            .await
            .expect("reload product")
            .is_none(),
        "product should not exist after deletion"
    );

    let variants = world
        .variant_repository()
        .list_by_product(product.id())
        .await
        .expect("list variants after cascade");

    assert!(
        variants.is_empty(),
        "cascade should remove both variants, got {variants:?}"
    );
    assert_ne!(first.id(), second.id());

    world.cleanup().await.expect("cleanup");
}

#[tokio::test]
async fn should_reject_delete_of_variable_product_with_mixed_variant_stock() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let mut world = StockWorld::new(pool);
    let (color, options) = world.create_select_attribute().await.expect("attribute");
    let product_type_id = world
        .create_product_type_with_axis(color.id())
        .await
        .expect("product type");
    let product = world
        .create_product(product_type_id, 0)
        .await
        .expect("product");

    let zero = world
        .add_variant(product.id(), color.id(), options[0], 0)
        .await
        .expect("zero variant");
    let stocked = world
        .add_variant(product.id(), color.id(), options[1], 2)
        .await
        .expect("stocked variant");

    let result = world.product_repository.delete(product.id()).await;

    assert!(
        matches!(result, Err(ProductRepositoryError::ProductHasStock)),
        "expected ProductHasStock, got {result:?}"
    );

    let variants = world
        .variant_repository()
        .list_by_product(product.id())
        .await
        .expect("reload variants");

    assert_eq!(
        variants.len(),
        2,
        "rejected deletion must leave both variants untouched"
    );

    let zero_stored = world
        .variant_repository()
        .find_by_id(product.id(), zero.id())
        .await
        .expect("reload zero variant")
        .expect("zero variant should still exist");
    let stocked_stored = world
        .variant_repository()
        .find_by_id(product.id(), stocked.id())
        .await
        .expect("reload stocked variant")
        .expect("stocked variant should still exist");

    assert_eq!(zero_stored.stock_quantity(), 0);
    assert_eq!(stocked_stored.stock_quantity(), 2);

    world.cleanup().await.expect("cleanup");
}

/// Stock increase (0 -> 5) at product level racing deletion of a
/// Simple product: exactly one legal serialization. Update-first
/// means deletion sees stock 5 under the product lock and is
/// rejected; delete-first means the update then finds the product
/// gone. The stock invariant is never bypassed.
#[tokio::test]
async fn concurrent_simple_stock_increase_vs_product_delete() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let mut world = StockWorld::new(pool);
    let (color, _) = world.create_select_attribute().await.expect("attribute");
    let product_type_id = world
        .create_product_type_with_axis(color.id())
        .await
        .expect("product type");
    let product = world
        .create_product(product_type_id, 0)
        .await
        .expect("product");

    let mut increased = product.clone();
    increased.change_stock_quantity(5).expect("valid stock");

    let update_repo = world.product_repository.clone();
    let delete_repo = world.product_repository.clone();

    let (update_result, delete_result) = tokio::join!(
        update_repo.update(increased, &[]),
        delete_repo.delete(product.id()),
    );

    let stored = world
        .product_repository
        .find_by_id(product.id())
        .await
        .expect("reload product");

    match (update_result, delete_result) {
        (Ok(_), Err(ProductRepositoryError::ProductHasStock)) => {
            let stored = stored.expect("update-first: product must exist");
            assert_eq!(stored.stock_quantity(), 5);
        }
        (Err(_), Ok(())) => {
            assert!(stored.is_none(), "delete-first: product must be gone");
        }
        (update, delete) => {
            panic!("illegal serialization: update={update:?} delete={delete:?} stored={stored:?}")
        }
    }

    world.cleanup().await.expect("cleanup");
}

/// Variant stock increase (0 -> 5) racing product deletion: the
/// variant update takes product -> variant locks and the deletion
/// takes the same locks, so the deletion either sees the raised
/// stock and is rejected, or commits first and the update then
/// finds the product gone.
#[tokio::test]
async fn concurrent_variant_stock_increase_vs_product_delete() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let mut world = StockWorld::new(pool);
    let (color, options) = world.create_select_attribute().await.expect("attribute");
    let product_type_id = world
        .create_product_type_with_axis(color.id())
        .await
        .expect("product type");
    let product = world
        .create_product(product_type_id, 0)
        .await
        .expect("product");
    let variant = world
        .add_variant(product.id(), color.id(), options[0], 0)
        .await
        .expect("variant");

    let mut increased = variant.clone();
    increased.change_stock_quantity(5).expect("valid stock");

    let variant_repo = world.variant_repository();
    let delete_repo = world.product_repository.clone();

    let (update_result, delete_result) = tokio::join!(
        variant_repo.update(increased),
        delete_repo.delete(product.id())
    );

    match (update_result, delete_result) {
        (Ok(_), Err(ProductRepositoryError::ProductHasStock)) => {
            let stored = world
                .variant_repository()
                .find_by_id(product.id(), variant.id())
                .await
                .expect("reload variant")
                .expect("update-first: variant must exist");
            assert_eq!(stored.stock_quantity(), 5);
            assert!(
                world
                    .product_repository
                    .find_by_id(product.id())
                    .await
                    .expect("reload product")
                    .is_some()
            );
        }
        (Err(ProductVariantRepositoryError::NotFound), Ok(())) => {
            assert!(
                world
                    .product_repository
                    .find_by_id(product.id())
                    .await
                    .expect("reload product")
                    .is_none()
            );
        }
        (update, delete) => {
            panic!("illegal serialization: update={update:?} delete={delete:?}")
        }
    }

    world.cleanup().await.expect("cleanup");
}

/// Stock decrease to zero (5 -> 0) racing deletion of a Simple
/// product: the update always lands (deletion can only reject
/// while stock is positive); deletion succeeds only if it locks
/// after the zeroing update committed.
#[tokio::test]
async fn concurrent_stock_decrease_to_zero_vs_product_delete() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let mut world = StockWorld::new(pool);
    let (color, _) = world.create_select_attribute().await.expect("attribute");
    let product_type_id = world
        .create_product_type_with_axis(color.id())
        .await
        .expect("product type");
    let product = world
        .create_product(product_type_id, 5)
        .await
        .expect("product");

    let mut zeroed = product.clone();
    zeroed.change_stock_quantity(0).expect("valid stock");

    let update_repo = world.product_repository.clone();
    let delete_repo = world.product_repository.clone();

    let (update_result, delete_result) = tokio::join!(
        update_repo.update(zeroed, &[]),
        delete_repo.delete(product.id())
    );

    update_result.expect("zeroing update must succeed in either serialization");

    let stored = world
        .product_repository
        .find_by_id(product.id())
        .await
        .expect("reload product");

    match delete_result {
        Ok(()) => {
            assert!(
                stored.is_none(),
                "delete after zeroing: product must be gone"
            );
        }
        Err(ProductRepositoryError::ProductHasStock) => {
            let stored = stored.expect("delete rejected: product must exist");
            assert_eq!(stored.stock_quantity(), 0, "zeroing update must be visible");
        }
        Err(error) => panic!("unexpected delete error: {error:?}"),
    }

    world.cleanup().await.expect("cleanup");
}

/// First-variant creation racing product deletion: creation takes
/// type -> product locks and deletion takes the product lock, so
/// either creation commits first (deletion then sees the zero-stock
/// variant and cascades) or deletion commits first (creation then
/// finds the product gone). No orphan variant can remain.
#[tokio::test]
async fn concurrent_variant_creation_vs_product_delete() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let mut world = StockWorld::new(pool);
    let (color, options) = world.create_select_attribute().await.expect("attribute");
    let product_type_id = world
        .create_product_type_with_axis(color.id())
        .await
        .expect("product type");
    let product = world
        .create_product(product_type_id, 0)
        .await
        .expect("product");

    let variant = ProductVariant::create(
        ProductVariantId::new(),
        product.id(),
        None,
        100,
        0,
        vec![VariantAttributeOption {
            attribute_id: color.id(),
            option_id: options[0],
        }],
        Utc::now(),
    )
    .expect("variant");

    let variant_repo = world.variant_repository();
    let delete_repo = world.product_repository.clone();
    let variant_for_insert = variant.clone();

    let (insert_result, delete_result) = tokio::join!(
        variant_repo.insert(variant_for_insert),
        delete_repo.delete(product.id()),
    );

    // The product (zero stock) is deletable in either serialization;
    // creation must then be either cascaded away or rejected with
    // NotFound. No other outcome is legal.
    delete_result.expect("zero-stock product deletion must succeed in either serialization");
    assert!(
        insert_result.is_ok()
            || matches!(insert_result, Err(ProductVariantRepositoryError::NotFound)),
        "creation must succeed-and-cascade or fail NotFound, got {insert_result:?}"
    );

    assert!(
        world
            .product_repository
            .find_by_id(product.id())
            .await
            .expect("reload product")
            .is_none(),
        "product must be gone in either serialization"
    );

    let remaining = world
        .variant_repository()
        .list_by_product(product.id())
        .await
        .expect("list variants after race");

    assert!(
        remaining.is_empty(),
        "no orphan variant may remain, got {remaining:?}"
    );
    assert!(
        world
            .variant_repository()
            .find_by_id(product.id(), variant.id())
            .await
            .expect("reload variant")
            .is_none()
    );

    world.cleanup().await.expect("cleanup");
}

#[tokio::test]
async fn should_reject_delete_of_variable_product_with_positive_product_level_stock() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let mut world = StockWorld::new(pool);
    let (color, options) = world.create_select_attribute().await.expect("attribute");
    let product_type_id = world
        .create_product_type_with_axis(color.id())
        .await
        .expect("product type");
    let product = world
        .create_product(product_type_id, 0)
        .await
        .expect("product");
    let variant = world
        .add_variant(product.id(), color.id(), options[0], 0)
        .await
        .expect("variant");

    // Simulate a legacy row stranded before the first-variant stock
    // guard existed: a Variable product still carrying positive
    // product-level stock. Deletion must reject defensively instead
    // of silently discarding that stock via the cascade.
    {
        let mut connection = world.pool.get().await.expect("connection");

        sql_query("UPDATE products SET stock_quantity = 5 WHERE id = $1")
            .bind::<sql_types::Uuid, _>(product.id().value())
            .execute(&mut connection)
            .await
            .expect("set legacy product stock");
    }

    let result = world.product_repository.delete(product.id()).await;

    assert!(
        matches!(result, Err(ProductRepositoryError::ProductHasStock)),
        "expected ProductHasStock, got {result:?}"
    );

    assert!(
        world
            .product_repository
            .find_by_id(product.id())
            .await
            .expect("reload product")
            .is_some(),
        "rejected deletion must leave the product untouched"
    );

    let stored_variant = world
        .variant_repository()
        .find_by_id(product.id(), variant.id())
        .await
        .expect("reload variant")
        .expect("variant should still exist");

    assert_eq!(stored_variant.stock_quantity(), 0);

    world.cleanup().await.expect("cleanup");
}

//! HTTP integration tests over the real router and a real
//! PostgreSQL test database. These cover the wiring the
//! repository-level suites cannot: authentication gating, request
//! validation, error-code mapping for the hardening rules
//! (§§4, 6, 7), product creation rejection of draft attributes
//! (§2), and nested variant option enrichment (§8).

mod common;

use std::sync::Arc;

use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode},
};
use chrono::Utc;
use diesel::{sql_query, sql_types};
use diesel_async::RunQueryDsl;
use serde_json::{Value, json};
use tower::ServiceExt;
use uuid::Uuid;

use byjens_shop::features::product::state::ProductState;
use byjens_shop::{
    app::{AppFeatureStates, AppState, AppStateOptions, router::app_router},
    features::{
        attribute::{
            application::{AttributeValueValidator, ports::AttributeRepository},
            domain::{
                Attribute, AttributeCode, AttributeDataType, AttributeId, AttributeOptionCode,
                AttributeOptionTitleEn, AttributeOptionTitleFa, AttributeTitleEn, AttributeTitleFa,
            },
            infrastructure::{PostgresAttributeReadRepository, PostgresAttributeRepository},
            state::{AttributeReaderState, AttributeState},
        },
        auth::state::AuthState,
        category::{
            application::ports::{
                AttributeCatalog as CategoryAttributeCatalog, CategoryFilterRepository,
                CategoryRepository, ProductTypeCatalog as CategoryProductTypeCatalog,
            },
            domain::Category,
            infrastructure::{PostgresCategoryFilterRepository, PostgresCategoryRepository},
            state::CategoryState,
        },
        delivery::{
            infrastructure::{
                PostgresDeliveryAddressRepository, PostgresDeliveryCatalogRepository,
            },
            state::DeliveryState,
        },
        inventory::{
            application::{
                ports::StockReservationRepository,
                stock_movement_commands::{ReceiveStock, ReceiveStockRequest},
            },
            domain::{InventoryItemId, WarehouseId},
            infrastructure::{
                PostgresStockMovementReadRepository, PostgresStockMovementRepository,
                PostgresStockReservationReadRepository, PostgresStockReservationRepository,
            },
            state::{InventoryReaderState, InventoryWriterState},
        },
        product::{
            application::ports::{
                AttributeCatalog, ProductRepository, ProductTypeCatalog, ProductVariantRepository,
            },
            domain::{
                Product, ProductId, ProductVariant, ProductVariantId, VariantAttributeOption,
            },
            infrastructure::{PostgresProductRepository, PostgresProductVariantRepository},
        },
        product_type::{
            application::ports::{
                AttributeCatalog as ProductTypeAttributeCatalog, AxisConfigRepository,
                ProductTypeReadRepository, ProductTypeRepository,
            },
            infrastructure::{
                PostgresAxisConfigRepository, PostgresProductTypeReadRepository,
                PostgresProductTypeRepository,
            },
            state::{ProductTypeReaderState, ProductTypeState},
        },
    },
    integrations::{
        category_attribute::CategoryAttributeCatalogAdapter,
        category_product_type::ProductTypeCatalogAdapter as CategoryProductTypeCatalogAdapter,
        product_attribute::AttributeCatalogAdapter,
        product_product_type::ProductTypeCatalogAdapter,
        product_type_attribute::ProductTypeAttributeCatalogAdapter,
    },
    shared::{
        database::DbPool,
        kernel::{AttributeOptionId, CategoryId},
    },
};

use common::fixtures::{AttributeFixtures, CategoryFixtures, ProductTypeFixtures};

const ADMIN_KEY: &str = "http-integration-admin-key";

type TestResult<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;

/// Mirrors `build_app` in bootstrap: the full composition over the
/// test pool, with a configured admin key.
fn build_app(pool: DbPool) -> Router {
    let category_repository: Arc<dyn CategoryRepository> =
        Arc::new(PostgresCategoryRepository::new(pool.clone()));
    let attribute_repository: Arc<dyn AttributeRepository> =
        Arc::new(PostgresAttributeRepository::new(pool.clone()));
    let attribute_read_repository: Arc<
        dyn byjens_shop::features::attribute::application::ports::AttributeReadRepository,
    > = Arc::new(PostgresAttributeReadRepository::new(pool.clone()));
    let product_type_repository: Arc<dyn ProductTypeRepository> =
        Arc::new(PostgresProductTypeRepository::new(pool.clone()));
    let product_type_read_repository: Arc<dyn ProductTypeReadRepository> =
        Arc::new(PostgresProductTypeReadRepository::new(pool.clone()));
    let category_filter_repository: Arc<dyn CategoryFilterRepository> =
        Arc::new(PostgresCategoryFilterRepository::new(pool.clone()));
    let product_variant_repository: Arc<dyn ProductVariantRepository> =
        Arc::new(PostgresProductVariantRepository::new(pool.clone()));
    let product_repository: Arc<dyn ProductRepository> =
        Arc::new(PostgresProductRepository::new(pool.clone()));

    let category_product_type_catalog: Arc<dyn CategoryProductTypeCatalog> = Arc::new(
        CategoryProductTypeCatalogAdapter::new(Arc::clone(&product_type_read_repository)),
    );
    let category_attribute_catalog: Arc<dyn CategoryAttributeCatalog> = Arc::new(
        CategoryAttributeCatalogAdapter::new(Arc::clone(&attribute_read_repository)),
    );
    let category_state = CategoryState::new(
        category_repository,
        category_filter_repository,
        category_product_type_catalog,
        category_attribute_catalog,
    );
    let attribute_state = AttributeState::new(Arc::clone(&attribute_repository));
    let attribute_reader_state = AttributeReaderState::new(Arc::clone(&attribute_read_repository));

    let attribute_catalog: Arc<dyn AttributeCatalog> = Arc::new(AttributeCatalogAdapter::new(
        Arc::new(AttributeValueValidator::new(Arc::clone(
            &attribute_read_repository,
        ))),
        Arc::clone(&attribute_read_repository),
    ));
    let product_type_catalog: Arc<dyn ProductTypeCatalog> = Arc::new(
        ProductTypeCatalogAdapter::new(Arc::clone(&product_type_read_repository)),
    );
    let product_state = ProductState::new(
        product_repository,
        Arc::clone(&product_variant_repository),
        attribute_catalog,
        product_type_catalog,
    );

    let product_type_attribute_catalog: Arc<dyn ProductTypeAttributeCatalog> = Arc::new(
        ProductTypeAttributeCatalogAdapter::new(Arc::clone(&attribute_read_repository)),
    );
    let axis_config_repository: Arc<dyn AxisConfigRepository> =
        Arc::new(PostgresAxisConfigRepository::new(pool.clone()));
    let product_type_state = ProductTypeState::new(
        product_type_repository,
        product_type_attribute_catalog,
        axis_config_repository,
    );
    let product_type_reader_state = ProductTypeReaderState::new(product_type_read_repository);
    let inventory_reader_state = InventoryReaderState::new(
        Arc::new(PostgresStockMovementReadRepository::new(pool.clone())),
        Arc::new(PostgresStockReservationReadRepository::new(pool.clone())),
    );
    let inventory_writer_repository: Arc<dyn StockReservationRepository> =
        Arc::new(PostgresStockReservationRepository::new(pool.clone()));
    let inventory_writer_state = InventoryWriterState::new(inventory_writer_repository);

    let state = AppState::new(
        AppFeatureStates {
            auth: AuthState::disabled(),
            delivery: DeliveryState::new(
                Arc::new(PostgresDeliveryAddressRepository::new(pool.clone())),
                Arc::new(PostgresDeliveryCatalogRepository::new(pool.clone())),
            ),
            category: category_state,
            attribute: attribute_state,
            attribute_reader: attribute_reader_state,
            product: product_state,
            product_type: product_type_state,
            product_type_reader: product_type_reader_state,
            inventory_reader: inventory_reader_state,
            inventory_writer: inventory_writer_state,
            order: None,
        },
        AppStateOptions {
            admin_api_key: Some(ADMIN_KEY.to_owned()),
            db_pool: Some(pool),
            request_timeout_secs: 30,
            cors_allowed_origins: Vec::new(),
        },
    );

    app_router(state)
}

async fn send(
    app: &Router,
    method: &str,
    uri: &str,
    body: Option<Value>,
    authenticated: bool,
) -> (StatusCode, Value) {
    let mut request = match method {
        "GET" => Request::get(uri),
        "POST" => Request::post(uri),
        "PUT" => Request::put(uri),
        "DELETE" => Request::delete(uri),
        _ => unreachable!("test helper supports GET/POST/PUT/DELETE"),
    };

    if authenticated {
        request = request.header("authorization", format!("Bearer {ADMIN_KEY}"));
    }

    let request = if let Some(body) = body {
        request
            .header("content-type", "application/json")
            .body(Body::from(body.to_string()))
            .expect("request builds")
    } else {
        request.body(Body::empty()).expect("request builds")
    };

    let response = app.clone().oneshot(request).await.expect("app responds");
    let status = response.status();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("body reads");
    let json: Value = serde_json::from_slice(&bytes)
        .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&bytes).into_owned()));

    (status, json)
}

async fn delete_rows(pool: &DbPool, statements: &[&str], id: Uuid) -> TestResult<()> {
    let mut connection = pool.get().await?;
    for statement in statements {
        sql_query(*statement)
            .bind::<sql_types::Uuid, _>(id)
            .execute(&mut connection)
            .await?;
    }
    Ok(())
}

async fn delete_attribute(pool: &DbPool, attribute_id: AttributeId) -> TestResult<()> {
    delete_rows(
        pool,
        &[
            "DELETE FROM attribute_options WHERE attribute_id = $1",
            "DELETE FROM attributes WHERE id = $1",
        ],
        attribute_id.value(),
    )
    .await
}

/// Builds a draft select attribute with one option, inserted
/// without activation (the fixtures only offer active selects).
async fn create_draft_select_attribute(
    repository: &PostgresAttributeRepository,
) -> TestResult<(Attribute, AttributeOptionId, chrono::DateTime<Utc>)> {
    let unique_id = Uuid::new_v4().simple().to_string();
    let now = Utc::now();

    let mut attribute = Attribute::create(
        AttributeId::new(),
        AttributeCode::new(format!("test-draft-{unique_id}"))?,
        AttributeTitleFa::new("رنگ")?,
        AttributeTitleEn::new("Color")?,
        None,
        AttributeDataType::Select,
        None,
        now,
    )?;

    let option_id = AttributeOptionId::new();
    attribute.add_option(
        option_id,
        AttributeOptionCode::new("red")?,
        AttributeOptionTitleFa::new("قرمز")?,
        AttributeOptionTitleEn::new("Red")?,
        now,
    )?;

    repository.insert(attribute.clone()).await?;

    Ok((attribute, option_id, now))
}

#[tokio::test]
async fn writes_require_admin_key_but_reads_are_public() {
    let pool = common::database::setup()
        .await
        .expect("Failed to connect to test database");
    let app = build_app(pool);

    let (status, body) = send(&app, "POST", "/products", Some(json!({})), false).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["code"], "UNAUTHORIZED");

    let (status, _) = send(&app, "GET", "/products", None, false).await;
    assert_eq!(status, StatusCode::OK);

    // With the key the request passes the auth gate and reaches
    // validation (which rejects the empty payload).
    let (status, _) = send(&app, "POST", "/products", Some(json!({})), true).await;
    assert_ne!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn product_type_activation_is_blocked_by_draft_axis_attribute() {
    let pool = common::database::setup()
        .await
        .expect("Failed to connect to test database");
    let app = build_app(pool.clone());

    let attribute_repository = PostgresAttributeRepository::new(pool.clone());
    let product_type_repository = PostgresProductTypeRepository::new(pool.clone());
    let mut product_type_fixtures =
        ProductTypeFixtures::new(&product_type_repository, pool.clone());

    let (draft_attribute, _option_id, _created_at) =
        create_draft_select_attribute(&attribute_repository)
            .await
            .expect("draft select attribute creates");

    let product_type = product_type_fixtures
        .create_product_type()
        .await
        .expect("draft product type creates");

    product_type_repository
        .attach_attribute(product_type.id(), draft_attribute.id(), false, true)
        .await
        .expect("axis attribute attaches to draft type");

    let uri = format!("/product-types/{}/activate", product_type.id().value());
    let (status, body) = send(&app, "POST", &uri, None, true).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["code"], "PRODUCT_TYPE_LINKED_ATTRIBUTE_NOT_ACTIVE");

    // Activating the attribute unblocks activation (§4 policy:
    // axis attributes must be active).
    let draft_attribute_id = draft_attribute.id();
    // Reload so the optimistic-lock token matches the stored
    // (microsecond-rounded) timestamp.
    let mut stored_attribute = attribute_repository
        .find_by_id(draft_attribute_id)
        .await
        .expect("attribute loads")
        .expect("attribute exists");
    let expected_updated_at = stored_attribute.updated_at();
    stored_attribute
        .activate(Utc::now())
        .expect("attribute activates");
    attribute_repository
        .update(stored_attribute, expected_updated_at)
        .await
        .expect("attribute activation persists");

    let (status, _) = send(&app, "POST", &uri, None, true).await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    product_type_fixtures.cleanup().await.expect("cleanup");
    delete_attribute(&pool, draft_attribute_id)
        .await
        .expect("cleanup");
}

#[tokio::test]
async fn category_filters_accept_only_select_attributes() {
    let pool = common::database::setup()
        .await
        .expect("Failed to connect to test database");
    let app = build_app(pool.clone());

    let category_repository = PostgresCategoryRepository::new(pool.clone());
    let attribute_repository = PostgresAttributeRepository::new(pool.clone());
    let mut category_fixtures = CategoryFixtures::new(&category_repository);
    let mut attribute_fixtures = AttributeFixtures::new(&attribute_repository, pool.clone());

    let category = category_fixtures
        .create_category(None)
        .await
        .expect("category creates");
    let text_attribute = attribute_fixtures
        .create_active_text_attribute()
        .await
        .expect("active text attribute creates");
    let (select_attribute, _option_ids) = attribute_fixtures
        .create_active_select_attribute()
        .await
        .expect("active select attribute creates");

    let uri = format!("/categories/{}/attributes", category.id().value());

    let (status, body) = send(
        &app,
        "PUT",
        &uri,
        Some(json!({ "attribute_ids": [text_attribute.id().value()] })),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["code"], "CATEGORY_FILTER_ATTRIBUTE_TYPE_NOT_SUPPORTED");

    let (status, _) = send(
        &app,
        "PUT",
        &uri,
        Some(json!({ "attribute_ids": [select_attribute.id().value()] })),
        true,
    )
    .await;
    assert!(
        status.is_success(),
        "select facet configure failed: {status}"
    );

    let (status, body) = send(&app, "GET", &uri, None, false).await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        body.to_string().contains(select_attribute.code().as_str()),
        "configured select attribute missing from category attributes: {body}"
    );

    category_fixtures.cleanup().await.expect("cleanup");
    attribute_fixtures.cleanup().await.expect("cleanup");
}

#[tokio::test]
async fn seeding_facets_from_product_type_rejects_non_select_links() {
    let pool = common::database::setup()
        .await
        .expect("Failed to connect to test database");
    let app = build_app(pool.clone());

    let attribute_repository = PostgresAttributeRepository::new(pool.clone());
    let product_type_repository = PostgresProductTypeRepository::new(pool.clone());
    let category_repository = PostgresCategoryRepository::new(pool.clone());
    let mut attribute_fixtures = AttributeFixtures::new(&attribute_repository, pool.clone());
    let mut product_type_fixtures =
        ProductTypeFixtures::new(&product_type_repository, pool.clone());

    let text_attribute = attribute_fixtures
        .create_active_text_attribute()
        .await
        .expect("active text attribute creates");
    let product_type = product_type_fixtures
        .create_product_type()
        .await
        .expect("draft product type creates");

    product_type_repository
        .attach_attribute(product_type.id(), text_attribute.id(), false, false)
        .await
        .expect("text attribute attaches");

    let unique_id = Uuid::new_v4().simple().to_string();
    let category = Category::create(
        format!("دسته آزمایشی {unique_id}"),
        format!("Test Category {unique_id}"),
        format!("test-category-{unique_id}"),
        Some("Category created for integration testing".to_string()),
        0,
        None,
        Some(product_type.id()),
    )
    .expect("category creates");
    let category_id: CategoryId = category.id();
    category_repository
        .insert(category)
        .await
        .expect("category persists");

    let uri = format!(
        "/categories/{}/attributes/seed-from-product-type",
        category_id.value()
    );
    let (status, body) = send(&app, "POST", &uri, None, true).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["code"], "CATEGORY_FILTER_ATTRIBUTE_TYPE_NOT_SUPPORTED");

    // The failed seed must not have replaced any configuration.
    let (status, attributes_body) = send(
        &app,
        "GET",
        &format!("/categories/{}/attributes", category_id.value()),
        None,
        false,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        !attributes_body
            .to_string()
            .contains(text_attribute.code().as_str()),
        "rejected seed must leave configuration untouched: {attributes_body}"
    );

    category_repository
        .delete(category_id)
        .await
        .expect("category cleanup");
    product_type_fixtures.cleanup().await.expect("cleanup");
    attribute_fixtures.cleanup().await.expect("cleanup");
}

#[tokio::test]
async fn product_creation_rejects_values_for_draft_attributes() {
    let pool = common::database::setup()
        .await
        .expect("Failed to connect to test database");
    let app = build_app(pool.clone());

    let attribute_repository = PostgresAttributeRepository::new(pool.clone());
    let product_type_repository = PostgresProductTypeRepository::new(pool.clone());
    let mut product_type_fixtures =
        ProductTypeFixtures::new(&product_type_repository, pool.clone());

    // Draft text attribute (fixture's create_attribute stays draft).
    let mut attribute_fixtures = AttributeFixtures::new(&attribute_repository, pool.clone());
    let draft_attribute = attribute_fixtures
        .create_attribute()
        .await
        .expect("draft text attribute creates");
    let draft_attribute_id = draft_attribute.id();

    let product_type = product_type_fixtures
        .create_product_type()
        .await
        .expect("draft product type creates");
    let product_type_id = product_type.id();

    product_type_repository
        .attach_attribute(product_type_id, draft_attribute_id, false, false)
        .await
        .expect("draft optional attribute attaches");

    // Reload so the optimistic-lock token matches the stored
    // row (attach bumps updated_at; PostgreSQL rounds to
    // microseconds).
    let mut product_type = product_type_repository
        .find_by_id(product_type_id)
        .await
        .expect("product type loads")
        .expect("product type exists");
    let expected_updated_at = product_type.updated_at();
    product_type.activate(Utc::now()).expect("type activates");
    product_type_repository
        .update(product_type, expected_updated_at)
        .await
        .expect("type activation persists");

    // Phase C: products bind to the type's published (sealed) axis
    // configuration version, so the type must publish one before a
    // product can be created.
    let axis_config_version_id = product_type_fixtures
        .publish_axis_config_version(product_type_id)
        .await
        .expect("axis config version publishes");

    let unique_id = Uuid::new_v4().simple().to_string();
    let payload = json!({
        "title_fa": "محصول آزمایشی",
        "title_en": "Test Product",
        "slug": format!("http-draft-{unique_id}"),
        "product_type_id": product_type_id.value(),
        "attribute_values": [
            { "attribute_id": draft_attribute_id.value(), "value": "متن آزمایشی" }
        ],
        "price_minor": 100,
        "stock_quantity": 0,
    });

    let (status, body) = send(&app, "POST", "/products", Some(payload.clone()), true).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["code"], "ATTRIBUTE_NOT_ACTIVE");

    // Same payload succeeds once the attribute is active.
    let mut stored = attribute_repository
        .find_by_id(draft_attribute_id)
        .await
        .expect("attribute loads")
        .expect("attribute exists");
    let expected = stored.updated_at();
    stored.activate(Utc::now()).expect("attribute activates");
    attribute_repository
        .update(stored, expected)
        .await
        .expect("attribute activation persists");

    let (status, body) = send(&app, "POST", "/products", Some(payload), true).await;
    assert_eq!(status, StatusCode::CREATED, "body: {body}");
    let product_id = body["body"]["id"]
        .as_str()
        .expect("created product id present")
        .to_owned();
    // Phase C: the response exposes the exact published version the
    // product was bound to; clients never supply it themselves.
    assert_eq!(
        body["body"]["axis_config_version_id"],
        axis_config_version_id.value().to_string()
    );

    delete_rows(
        &pool,
        &["DELETE FROM products WHERE id = $1"],
        product_id.parse().expect("uuid"),
    )
    .await
    .expect("product cleanup");
    product_type_fixtures.cleanup().await.expect("cleanup");
    attribute_fixtures.cleanup().await.expect("cleanup");
}

#[tokio::test]
async fn variant_responses_include_nested_attribute_and_option_details() {
    let pool = common::database::setup()
        .await
        .expect("Failed to connect to test database");
    let app = build_app(pool.clone());

    let attribute_repository = PostgresAttributeRepository::new(pool.clone());
    let product_type_repository = PostgresProductTypeRepository::new(pool.clone());
    let product_repository = PostgresProductRepository::new(pool.clone());
    let variant_repository = PostgresProductVariantRepository::new(pool.clone());
    let mut attribute_fixtures = AttributeFixtures::new(&attribute_repository, pool.clone());
    let mut product_type_fixtures =
        ProductTypeFixtures::new(&product_type_repository, pool.clone());

    let (select_attribute, option_ids) = attribute_fixtures
        .create_active_select_attribute()
        .await
        .expect("active select attribute creates");

    let product_type = product_type_fixtures
        .create_product_type()
        .await
        .expect("draft product type creates");
    let product_type_id = product_type.id();

    product_type_repository
        .attach_attribute(product_type_id, select_attribute.id(), false, true)
        .await
        .expect("axis attribute attaches");

    // Reload so the optimistic-lock token matches the stored
    // row (attach bumps updated_at; PostgreSQL rounds to
    // microseconds).
    let mut product_type = product_type_repository
        .find_by_id(product_type_id)
        .await
        .expect("product type loads")
        .expect("product type exists");
    let expected_updated_at = product_type.updated_at();
    product_type.activate(Utc::now()).expect("type activates");
    product_type_repository
        .update(product_type, expected_updated_at)
        .await
        .expect("type activation persists");

    let axis_config_version_id = product_type_fixtures
        .publish_axis_config_version(product_type_id)
        .await
        .expect("axis config version publishes");

    let unique_id = Uuid::new_v4().simple().to_string();
    let product = Product::create(
        ProductId::new(),
        format!("محصول آزمایشی {unique_id}"),
        format!("Test Product {unique_id}"),
        format!("test-product-{unique_id}"),
        None,
        product_type_id,
        axis_config_version_id,
        Utc::now(),
    )
    .expect("product creates");
    let product_id = product.id();

    product_repository
        .insert(product)
        .await
        .expect("product persists");

    let variant = ProductVariant::create(
        ProductVariantId::new(),
        product_id,
        Some(format!("VAR-{unique_id}")),
        12_900,
        7,
        vec![VariantAttributeOption {
            attribute_id: select_attribute.id(),
            option_id: option_ids[0],
        }],
        Utc::now(),
    )
    .expect("variant creates");
    let variant_id = variant.id();

    variant_repository
        .insert(variant)
        .await
        .expect("variant persists");

    let assert_nested = |option: &Value| {
        assert_eq!(
            option["attribute_id"],
            select_attribute.id().value().to_string()
        );
        assert_eq!(option["option_id"], option_ids[0].value().to_string());
        assert_eq!(
            option["attribute"]["id"],
            select_attribute.id().value().to_string()
        );
        assert_eq!(
            option["attribute"]["code"],
            select_attribute.code().as_str()
        );
        assert_eq!(option["attribute"]["data_type"], "select");
        assert_eq!(option["option"]["id"], option_ids[0].value().to_string());
        assert_eq!(option["option"]["code"], "red");
        assert_eq!(option["option"]["title_en"], "Red");
    };

    // Embedded in the product representation.
    let (status, body) = send(
        &app,
        "GET",
        &format!("/products/{}", product_id.value()),
        None,
        false,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["body"]["mode"], "variable");
    let options = &body["body"]["variants"][0]["options"];
    assert_eq!(options.as_array().expect("options array").len(), 1);
    assert_nested(&options[0]);

    // Standalone list endpoint.
    let (status, body) = send(
        &app,
        "GET",
        &format!("/products/{}/variants", product_id.value()),
        None,
        false,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["body"].as_array().expect("variants array").len(), 1);
    assert_nested(&body["body"][0]["options"][0]);

    // Standalone get-by-id endpoint.
    let (status, body) = send(
        &app,
        "GET",
        &format!(
            "/products/{}/variants/{}",
            product_id.value(),
            variant_id.value()
        ),
        None,
        false,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_nested(&body["body"]["options"][0]);

    delete_rows(
        &pool,
        &["DELETE FROM products WHERE id = $1"],
        product_id.value(),
    )
    .await
    .expect("product cleanup");
    product_type_fixtures.cleanup().await.expect("cleanup");
    attribute_fixtures.cleanup().await.expect("cleanup");
}

// --------------------------------------------------
// Axis configuration versions (Phase B)
// --------------------------------------------------

#[tokio::test]
async fn axis_config_lifecycle_over_http() {
    let pool = common::database::setup()
        .await
        .expect("Failed to connect to test database");
    let app = build_app(pool.clone());

    let product_type_repository = PostgresProductTypeRepository::new(pool.clone());
    let attribute_repository = PostgresAttributeRepository::new(pool.clone());
    let mut product_type_fixtures =
        ProductTypeFixtures::new(&product_type_repository, pool.clone());
    let mut attribute_fixtures = AttributeFixtures::new(&attribute_repository, pool.clone());

    let product_type = product_type_fixtures
        .create_product_type()
        .await
        .expect("draft product type creates");
    let (attribute, _option_ids) = attribute_fixtures
        .create_active_select_attribute()
        .await
        .expect("active select attribute creates");

    product_type_repository
        .attach_attribute(product_type.id(), attribute.id(), false, false)
        .await
        .expect("attribute attaches");

    let base = format!("/product-types/{}", product_type.id().value());

    // Before any seal there is no current version.
    let (status, body) = send(
        &app,
        "GET",
        &format!("{base}/axis-config/current"),
        None,
        true,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["code"], "PRODUCT_TYPE_AXIS_CONFIG_NOT_FOUND");

    // Create the draft.
    let (status, body) = send(
        &app,
        "POST",
        &format!("{base}/axis-config/draft"),
        None,
        true,
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(body["code"], "PRODUCT_TYPE_AXIS_CONFIG_DRAFT_CREATED");
    assert_eq!(body["body"]["status"], "draft");
    assert_eq!(body["body"]["version_no"], 1);
    let version_id = body["body"]["version_id"]
        .as_str()
        .expect("version id present")
        .to_owned();

    // Still no current version: creating a draft never moves the pointer.
    let (status, _) = send(
        &app,
        "GET",
        &format!("{base}/axis-config/current"),
        None,
        true,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // Add the axis.
    let axis_uri = format!("{base}/axis-config/versions/{version_id}/axes");
    let (status, _) = send(
        &app,
        "POST",
        &axis_uri,
        Some(json!({ "attribute_id": attribute.id().value() })),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    // Seal publishes atomically.
    let (status, body) = send(
        &app,
        "POST",
        &format!("{base}/axis-config/versions/{version_id}/seal"),
        None,
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["code"], "PRODUCT_TYPE_AXIS_CONFIG_SEALED");
    assert_eq!(body["body"]["status"], "sealed");
    assert_eq!(
        body["body"]["axis_attribute_ids"][0],
        attribute.id().value().to_string()
    );

    // Current now resolves to the sealed version.
    let (status, body) = send(
        &app,
        "GET",
        &format!("{base}/axis-config/current"),
        None,
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["body"]["version_id"], version_id);

    // Specific version read.
    let (status, body) = send(
        &app,
        "GET",
        &format!("{base}/axis-config/versions/{version_id}"),
        None,
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["body"]["status"], "sealed");

    // History list.
    let (status, body) = send(
        &app,
        "GET",
        &format!("{base}/axis-config/versions"),
        None,
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["body"]["items"].as_array().expect("items").len(), 1);
    assert_eq!(body["body"]["items"][0]["status"], "sealed");
    assert_eq!(body["body"]["items"][0]["axis_count"], 1);

    // The referenced link is historical now: detach is rejected
    // with a meaningful API error.
    let (status, body) = send(
        &app,
        "DELETE",
        &format!("{base}/attributes/{}", attribute.id().value()),
        None,
        true,
    )
    .await;
    assert_eq!(
        status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "detach response body: {body}"
    );
    assert_eq!(
        body["code"],
        "PRODUCT_TYPE_ATTRIBUTE_REFERENCED_BY_AXIS_CONFIG"
    );

    product_type_fixtures.cleanup().await.expect("cleanup");
    attribute_fixtures.cleanup().await.expect("cleanup");
}

#[tokio::test]
async fn axis_config_error_mapping_over_http() {
    let pool = common::database::setup()
        .await
        .expect("Failed to connect to test database");
    let app = build_app(pool.clone());

    let product_type_repository = PostgresProductTypeRepository::new(pool.clone());
    let attribute_repository = PostgresAttributeRepository::new(pool.clone());
    let mut product_type_fixtures =
        ProductTypeFixtures::new(&product_type_repository, pool.clone());
    let mut attribute_fixtures = AttributeFixtures::new(&attribute_repository, pool.clone());

    let product_type = product_type_fixtures
        .create_product_type()
        .await
        .expect("draft product type creates");
    let other_type = product_type_fixtures
        .create_product_type()
        .await
        .expect("second draft product type creates");

    let (linked_attribute, _option_ids) = attribute_fixtures
        .create_active_select_attribute()
        .await
        .expect("linked attribute creates");
    let (unlinked_attribute, _option_ids) = attribute_fixtures
        .create_active_select_attribute()
        .await
        .expect("unlinked attribute creates");
    let text_attribute = attribute_fixtures
        .create_active_text_attribute()
        .await
        .expect("text attribute creates");

    product_type_repository
        .attach_attribute(product_type.id(), linked_attribute.id(), false, false)
        .await
        .expect("select attribute attaches");
    product_type_repository
        .attach_attribute(product_type.id(), text_attribute.id(), false, false)
        .await
        .expect("text attribute attaches");

    let base = format!("/product-types/{}", product_type.id().value());

    let (status, body) = send(
        &app,
        "POST",
        &format!("{base}/axis-config/draft"),
        None,
        true,
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let version_id = body["body"]["version_id"]
        .as_str()
        .expect("version id present")
        .to_owned();
    let axes_uri = format!("{base}/axis-config/versions/{version_id}/axes");

    // A second draft for the same product type conflicts.
    let (status, body) = send(
        &app,
        "POST",
        &format!("{base}/axis-config/draft"),
        None,
        true,
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(
        body["code"],
        "PRODUCT_TYPE_AXIS_CONFIG_DRAFT_ALREADY_EXISTS"
    );

    // Unlinked attribute cannot become an axis.
    let (status, body) = send(
        &app,
        "POST",
        &axes_uri,
        Some(json!({ "attribute_id": unlinked_attribute.id().value() })),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["code"], "PRODUCT_TYPE_ATTRIBUTE_NOT_LINKED");

    // Non-select attribute cannot become an axis.
    let (status, body) = send(
        &app,
        "POST",
        &axes_uri,
        Some(json!({ "attribute_id": text_attribute.id().value() })),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["code"], "PRODUCT_TYPE_AXIS_ATTRIBUTE_NOT_SELECT");

    // Happy path add, then duplicate add conflicts.
    let (status, _) = send(
        &app,
        "POST",
        &axes_uri,
        Some(json!({ "attribute_id": linked_attribute.id().value() })),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (status, body) = send(
        &app,
        "POST",
        &axes_uri,
        Some(json!({ "attribute_id": linked_attribute.id().value() })),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(body["code"], "PRODUCT_TYPE_AXIS_CONFIG_DUPLICATE_AXIS");

    // Removing an axis that is not in the draft is a 404.
    let (status, body) = send(
        &app,
        "DELETE",
        &format!("{axes_uri}/{}", text_attribute.id().value()),
        None,
        true,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["code"], "PRODUCT_TYPE_AXIS_CONFIG_AXIS_NOT_FOUND");

    // Another product type cannot see this version.
    let (status, body) = send(
        &app,
        "GET",
        &format!(
            "/product-types/{}/axis-config/versions/{version_id}",
            other_type.id().value()
        ),
        None,
        true,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["code"], "PRODUCT_TYPE_AXIS_CONFIG_VERSION_NOT_FOUND");

    // A draft (inactive) select attribute may be added to a draft
    // but blocks sealing until activated.
    let (draft_attribute, _option_id, _created_at) =
        create_draft_select_attribute(&attribute_repository)
            .await
            .expect("draft select attribute creates");
    product_type_repository
        .attach_attribute(product_type.id(), draft_attribute.id(), false, false)
        .await
        .expect("draft attribute attaches");

    let (status, _) = send(
        &app,
        "POST",
        &axes_uri,
        Some(json!({ "attribute_id": draft_attribute.id().value() })),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let seal_uri = format!("{base}/axis-config/versions/{version_id}/seal");
    let (status, body) = send(&app, "POST", &seal_uri, None, true).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["code"], "PRODUCT_TYPE_AXIS_ATTRIBUTE_NOT_ACTIVE");

    // Activating the attribute unblocks sealing; the failed seal
    // left the draft editable (atomic rollback).
    let draft_attribute_id = draft_attribute.id();
    let mut stored_attribute = attribute_repository
        .find_by_id(draft_attribute_id)
        .await
        .expect("attribute loads")
        .expect("attribute exists");
    let expected_updated_at = stored_attribute.updated_at();
    stored_attribute
        .activate(Utc::now())
        .expect("attribute activates");
    attribute_repository
        .update(stored_attribute, expected_updated_at)
        .await
        .expect("attribute activation persists");

    let (status, body) = send(&app, "POST", &seal_uri, None, true).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        body["body"]["axis_attribute_ids"]
            .as_array()
            .expect("axes")
            .len(),
        2
    );

    // Sealed versions are immutable over HTTP too.
    let (status, body) = send(&app, "POST", &seal_uri, None, true).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(body["code"], "PRODUCT_TYPE_AXIS_CONFIG_SEALED");

    product_type_fixtures.cleanup().await.expect("cleanup");
    attribute_fixtures.cleanup().await.expect("cleanup");
    delete_attribute(&pool, draft_attribute_id)
        .await
        .expect("draft attribute cleanup");
}

#[tokio::test]
async fn stock_movement_detail_is_available_through_the_nested_inventory_route() {
    let pool = common::database::setup()
        .await
        .expect("guarded test database");
    let app = build_app(pool.clone());
    let item_id = InventoryItemId::new();
    let warehouse_id = WarehouseId::new();
    let mut connection = pool.get().await.expect("test connection");
    let code = format!(
        "H-{}",
        Uuid::new_v4().simple().to_string()[..20].to_ascii_uppercase()
    );
    sql_query(
        "INSERT INTO warehouses (id, code, name, status, created_at, updated_at) VALUES ($1, $2, 'Movement Detail HTTP Warehouse', 'active', now(), now())",
    )
    .bind::<sql_types::Uuid, _>(warehouse_id.value())
    .bind::<sql_types::Text, _>(code)
    .execute(&mut connection)
    .await
    .expect("warehouse fixture");
    sql_query(
        "INSERT INTO inventory_items (id, sellable_item_id, created_at, status, lifecycle_revision) VALUES ($1, $2, now(), 'active', 1)",
    )
    .bind::<sql_types::Uuid, _>(item_id.value())
    .bind::<sql_types::Uuid, _>(Uuid::new_v4())
    .execute(&mut connection)
    .await
    .expect("inventory item fixture");
    drop(connection);

    let command_repository = Arc::new(PostgresStockMovementRepository::new(pool));
    let created = ReceiveStock::new(command_repository)
        .execute(ReceiveStockRequest {
            inventory_item_id: item_id,
            warehouse_id,
            quantity: 9,
            reason_code: None,
            idempotency_key: Uuid::new_v4(),
            source: None,
        })
        .await
        .expect("receipt");
    let uri = format!(
        "/inventory/items/{}/warehouses/{}/movements/{}",
        item_id.value(),
        warehouse_id.value(),
        created.movement.id().value()
    );

    let (status, body) = send(&app, "GET", &uri, None, false).await;
    assert_eq!(status, StatusCode::OK, "body: {body}");
    assert_eq!(body["code"], "STOCK_MOVEMENT_RETRIEVED");
    assert_eq!(
        body["body"]["id"],
        created.movement.id().value().to_string()
    );
    assert_eq!(body["body"]["sequence"], 1);
    assert_eq!(body["body"]["quantity_delta"], 9);
    assert_eq!(body["body"]["quantity_after"], 9);

    let wrong_scope_uri = format!(
        "/inventory/items/{}/warehouses/{}/movements/{}",
        InventoryItemId::new().value(),
        warehouse_id.value(),
        created.movement.id().value()
    );
    let (status, body) = send(&app, "GET", &wrong_scope_uri, None, false).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["code"], "STOCK_MOVEMENT_NOT_FOUND");
}

//! Axis configuration versioning: draft editing, atomic
//! seal-and-publish, sealed immutability, historical
//! preservation, cross-type rejection, rollback on failed
//! validation, and deterministic concurrency proofs (the seal
//! transaction locks product type row -> version row ->
//! attribute rows, mirroring activation's protocol).

use std::sync::Arc;
use std::time::Duration;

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
        product_type::{
            application::ports::{
                AxisConfigRepository, AxisConfigRepositoryError, ProductTypeReadRepository,
                ProductTypeRepository, ProductTypeRepositoryError,
            },
            domain::{AxisConfigStatus, ProductType},
            infrastructure::persistence::{
                PostgresAxisConfigRepository, PostgresProductTypeReadRepository,
                PostgresProductTypeRepository,
            },
        },
    },
    shared::{database::DbPool, kernel::ProductTypeId},
};

use crate::common::{
    database,
    fixtures::{AttributeFixtures, ProductTypeFixtures},
};

#[derive(diesel::QueryableByName)]
struct CountRow {
    #[diesel(sql_type = diesel::sql_types::BigInt)]
    count: i64,
}

#[derive(diesel::QueryableByName)]
struct PidRow {
    #[diesel(sql_type = diesel::sql_types::Integer)]
    pid: i32,
}

/// Waits until PostgreSQL reports a session blocked on a lock
/// held by `blocker_pid` while running a query against
/// `relation` (mirrors the activation suite's helper).
async fn wait_for_lock_waiter(pool: &DbPool, blocker_pid: i32, relation: &str) -> bool {
    let pattern = format!("%\"{relation}\"%");
    let deadline = std::time::Instant::now() + Duration::from_secs(10);

    loop {
        let Ok(mut conn) = pool.get().await else {
            return false;
        };
        let waiting = sql_query(
            "SELECT count(*) AS count FROM pg_stat_activity \
             WHERE wait_event_type = 'Lock' \
               AND $1 = ANY (pg_blocking_pids(pid)) \
               AND query LIKE $2",
        )
        .bind::<sql_types::Integer, _>(blocker_pid)
        .bind::<sql_types::Text, _>(&pattern)
        .get_result::<CountRow>(&mut conn)
        .await;

        if matches!(waiting, Ok(row) if row.count > 0) {
            return true;
        }

        if std::time::Instant::now() >= deadline {
            return false;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
}

/// Creates a draft (not yet active) select attribute with one
/// option, inserted directly so its lifecycle is controlled by
/// the test. Caller cleans up with `delete_attribute_rows`.
async fn create_draft_select_attribute(repository: &PostgresAttributeRepository) -> Attribute {
    let unique_id = Uuid::new_v4().simple().to_string();
    let now = Utc::now();

    let mut attribute = Attribute::create(
        AttributeId::new(),
        AttributeCode::new(format!("test-draft-sel-{unique_id}")).expect("code"),
        AttributeTitleFa::new("رنگ").expect("title fa"),
        AttributeTitleEn::new("Color").expect("title en"),
        None,
        AttributeDataType::Select,
        None,
        now,
    )
    .expect("draft select attribute creates");

    attribute
        .add_option(
            AttributeOptionId::new(),
            AttributeOptionCode::new("red").expect("option code"),
            AttributeOptionTitleFa::new("قرمز").expect("option title fa"),
            AttributeOptionTitleEn::new("Red").expect("option title en"),
            now,
        )
        .expect("option adds");

    repository
        .insert(attribute.clone())
        .await
        .expect("attribute inserts");

    attribute
}

async fn delete_attribute_rows(pool: &DbPool, attribute_id: AttributeId) {
    let mut connection = pool.get().await.expect("pool connection");
    sql_query("DELETE FROM attribute_options WHERE attribute_id = $1")
        .bind::<sql_types::Uuid, _>(attribute_id.value())
        .execute(&mut connection)
        .await
        .expect("options delete");
    sql_query("DELETE FROM attributes WHERE id = $1")
        .bind::<sql_types::Uuid, _>(attribute_id.value())
        .execute(&mut connection)
        .await
        .expect("attribute deletes");
}

async fn current_pointer(
    repository: &PostgresProductTypeRepository,
    product_type_id: ProductTypeId,
) -> Option<Uuid> {
    repository
        .find_by_id(product_type_id)
        .await
        .expect("product type loads")
        .expect("product type exists")
        .current_axis_config_version_id()
        .map(|version_id| version_id.value())
}

#[tokio::test]
async fn create_draft_starts_empty_and_second_draft_is_rejected() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let product_type_repository = PostgresProductTypeRepository::new(pool.clone());
    let axis_repository = PostgresAxisConfigRepository::new(pool.clone());
    let mut product_type_fixtures =
        ProductTypeFixtures::new(&product_type_repository, pool.clone());

    let product_type: ProductType = product_type_fixtures
        .create_product_type()
        .await
        .expect("product type creates");

    let draft = axis_repository
        .create_draft(product_type.id(), Utc::now())
        .await
        .expect("draft creates");

    assert_eq!(draft.status(), AxisConfigStatus::Draft);
    assert_eq!(draft.version_no().value(), 1);
    assert!(draft.axes().is_empty());
    assert_eq!(draft.sealed_at(), None);

    // The current pointer must not move when a draft is created.
    assert_eq!(
        current_pointer(&product_type_repository, product_type.id()).await,
        None
    );

    let second = axis_repository
        .create_draft(product_type.id(), Utc::now())
        .await;
    assert!(matches!(
        second,
        Err(AxisConfigRepositoryError::DraftAlreadyExists)
    ));

    product_type_fixtures.cleanup().await.expect("cleanup");
}

#[tokio::test]
async fn add_axis_requires_existing_link() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let product_type_repository = PostgresProductTypeRepository::new(pool.clone());
    let axis_repository = PostgresAxisConfigRepository::new(pool.clone());
    let attribute_repository = PostgresAttributeRepository::new(pool.clone());
    let mut product_type_fixtures =
        ProductTypeFixtures::new(&product_type_repository, pool.clone());
    let mut attribute_fixtures = AttributeFixtures::new(&attribute_repository, pool.clone());

    let product_type = product_type_fixtures
        .create_product_type()
        .await
        .expect("product type creates");
    let (attribute, _option_ids) = attribute_fixtures
        .create_active_select_attribute()
        .await
        .expect("active select attribute creates");

    let draft = axis_repository
        .create_draft(product_type.id(), Utc::now())
        .await
        .expect("draft creates");

    // Not linked to this product type.
    let result = axis_repository
        .add_axis(product_type.id(), draft.id(), attribute.id())
        .await;
    assert!(matches!(
        result,
        Err(AxisConfigRepositoryError::AttributeNotLinked)
    ));

    product_type_fixtures.cleanup().await.expect("cleanup");
    attribute_fixtures.cleanup().await.expect("cleanup");
}

#[tokio::test]
async fn add_and_remove_axes_on_draft_preserves_order() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let product_type_repository = PostgresProductTypeRepository::new(pool.clone());
    let axis_repository = PostgresAxisConfigRepository::new(pool.clone());
    let read_repository = PostgresProductTypeReadRepository::new(pool.clone());
    let attribute_repository = PostgresAttributeRepository::new(pool.clone());
    let mut product_type_fixtures =
        ProductTypeFixtures::new(&product_type_repository, pool.clone());
    let mut attribute_fixtures = AttributeFixtures::new(&attribute_repository, pool.clone());

    let product_type = product_type_fixtures
        .create_product_type()
        .await
        .expect("product type creates");
    let (first, _ids) = attribute_fixtures
        .create_active_select_attribute()
        .await
        .expect("first attribute creates");
    let (second, _ids) = attribute_fixtures
        .create_active_select_attribute()
        .await
        .expect("second attribute creates");

    for attribute in [&first, &second] {
        product_type_repository
            .attach_attribute(product_type.id(), attribute.id(), false, false)
            .await
            .expect("attribute attaches");
    }

    let draft = axis_repository
        .create_draft(product_type.id(), Utc::now())
        .await
        .expect("draft creates");

    axis_repository
        .add_axis(product_type.id(), draft.id(), first.id())
        .await
        .expect("first axis adds");
    axis_repository
        .add_axis(product_type.id(), draft.id(), second.id())
        .await
        .expect("second axis adds");

    // Duplicate add is rejected.
    let duplicate = axis_repository
        .add_axis(product_type.id(), draft.id(), first.id())
        .await;
    assert!(matches!(
        duplicate,
        Err(AxisConfigRepositoryError::DuplicateAxis)
    ));

    let snapshot = read_repository
        .find_axis_config_version(product_type.id(), draft.id())
        .await
        .expect("version reads")
        .expect("version exists");
    assert_eq!(snapshot.attribute_ids, vec![first.id(), second.id()]);

    axis_repository
        .remove_axis(product_type.id(), draft.id(), first.id())
        .await
        .expect("first axis removes");

    let removing_again = axis_repository
        .remove_axis(product_type.id(), draft.id(), first.id())
        .await;
    assert!(matches!(
        removing_again,
        Err(AxisConfigRepositoryError::AxisNotFound)
    ));

    let snapshot = read_repository
        .find_axis_config_version(product_type.id(), draft.id())
        .await
        .expect("version reads")
        .expect("version exists");
    assert_eq!(snapshot.attribute_ids, vec![second.id()]);

    product_type_fixtures.cleanup().await.expect("cleanup");
    attribute_fixtures.cleanup().await.expect("cleanup");
}

#[tokio::test]
async fn seal_empty_draft_publishes_current_version() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let product_type_repository = PostgresProductTypeRepository::new(pool.clone());
    let axis_repository = PostgresAxisConfigRepository::new(pool.clone());
    let read_repository = PostgresProductTypeReadRepository::new(pool.clone());
    let mut product_type_fixtures =
        ProductTypeFixtures::new(&product_type_repository, pool.clone());

    let product_type = product_type_fixtures
        .create_product_type()
        .await
        .expect("product type creates");

    let draft = axis_repository
        .create_draft(product_type.id(), Utc::now())
        .await
        .expect("draft creates");

    assert!(
        read_repository
            .find_current_axis_config(product_type.id())
            .await
            .expect("current reads")
            .is_none()
    );

    let sealed = axis_repository
        .seal_and_publish(product_type.id(), draft.id(), Utc::now())
        .await
        .expect("empty draft seals");

    assert_eq!(sealed.status(), AxisConfigStatus::Sealed);
    assert!(sealed.sealed_at().is_some());
    assert_eq!(
        current_pointer(&product_type_repository, product_type.id()).await,
        Some(draft.id().value())
    );

    let current = read_repository
        .find_current_axis_config(product_type.id())
        .await
        .expect("current reads")
        .expect("current exists after seal");
    assert_eq!(current.version_id, draft.id());
    assert!(current.attribute_ids.is_empty());

    product_type_fixtures.cleanup().await.expect("cleanup");
}

#[tokio::test]
async fn seal_non_empty_draft_publishes_axes_and_preserves_history() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let product_type_repository = PostgresProductTypeRepository::new(pool.clone());
    let axis_repository = PostgresAxisConfigRepository::new(pool.clone());
    let read_repository = PostgresProductTypeReadRepository::new(pool.clone());
    let attribute_repository = PostgresAttributeRepository::new(pool.clone());
    let mut product_type_fixtures =
        ProductTypeFixtures::new(&product_type_repository, pool.clone());
    let mut attribute_fixtures = AttributeFixtures::new(&attribute_repository, pool.clone());

    let product_type = product_type_fixtures
        .create_product_type()
        .await
        .expect("product type creates");
    let (first, _ids) = attribute_fixtures
        .create_active_select_attribute()
        .await
        .expect("first attribute creates");
    let (second, _ids) = attribute_fixtures
        .create_active_select_attribute()
        .await
        .expect("second attribute creates");

    for attribute in [&first, &second] {
        product_type_repository
            .attach_attribute(product_type.id(), attribute.id(), false, false)
            .await
            .expect("attribute attaches");
    }

    // Version 1: axes [first], sealed.
    let draft_one = axis_repository
        .create_draft(product_type.id(), Utc::now())
        .await
        .expect("first draft creates");
    axis_repository
        .add_axis(product_type.id(), draft_one.id(), first.id())
        .await
        .expect("axis adds");
    axis_repository
        .seal_and_publish(product_type.id(), draft_one.id(), Utc::now())
        .await
        .expect("first version seals");

    // Version 2: axes [second], sealed; v1 must be preserved.
    let draft_two = axis_repository
        .create_draft(product_type.id(), Utc::now())
        .await
        .expect("second draft creates");
    assert_eq!(draft_two.version_no().value(), 2);
    axis_repository
        .add_axis(product_type.id(), draft_two.id(), second.id())
        .await
        .expect("axis adds");
    axis_repository
        .seal_and_publish(product_type.id(), draft_two.id(), Utc::now())
        .await
        .expect("second version seals");

    let historical = read_repository
        .find_axis_config_version(product_type.id(), draft_one.id())
        .await
        .expect("historical version reads")
        .expect("historical version exists");
    assert_eq!(historical.status, AxisConfigStatus::Sealed);
    assert_eq!(historical.attribute_ids, vec![first.id()]);

    let current = read_repository
        .find_current_axis_config(product_type.id())
        .await
        .expect("current reads")
        .expect("current exists");
    assert_eq!(current.version_id, draft_two.id());
    assert_eq!(current.attribute_ids, vec![second.id()]);

    let versions = read_repository
        .list_axis_config_versions(product_type.id())
        .await
        .expect("versions list")
        .expect("product type exists");
    assert_eq!(versions.len(), 2);
    assert_eq!(versions[0].version_id, draft_one.id());
    assert_eq!(versions[0].axis_count, 1);
    assert_eq!(versions[1].version_id, draft_two.id());
    assert_eq!(versions[1].axis_count, 1);

    product_type_fixtures.cleanup().await.expect("cleanup");
    attribute_fixtures.cleanup().await.expect("cleanup");
}

#[tokio::test]
async fn sealed_version_rejects_all_edits() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let product_type_repository = PostgresProductTypeRepository::new(pool.clone());
    let axis_repository = PostgresAxisConfigRepository::new(pool.clone());
    let attribute_repository = PostgresAttributeRepository::new(pool.clone());
    let mut product_type_fixtures =
        ProductTypeFixtures::new(&product_type_repository, pool.clone());
    let mut attribute_fixtures = AttributeFixtures::new(&attribute_repository, pool.clone());

    let product_type = product_type_fixtures
        .create_product_type()
        .await
        .expect("product type creates");
    let (attribute, _ids) = attribute_fixtures
        .create_active_select_attribute()
        .await
        .expect("attribute creates");
    let (other, _ids) = attribute_fixtures
        .create_active_select_attribute()
        .await
        .expect("other attribute creates");

    for attr in [&attribute, &other] {
        product_type_repository
            .attach_attribute(product_type.id(), attr.id(), false, false)
            .await
            .expect("attribute attaches");
    }

    let draft = axis_repository
        .create_draft(product_type.id(), Utc::now())
        .await
        .expect("draft creates");
    axis_repository
        .add_axis(product_type.id(), draft.id(), attribute.id())
        .await
        .expect("axis adds");
    axis_repository
        .seal_and_publish(product_type.id(), draft.id(), Utc::now())
        .await
        .expect("version seals");

    let add = axis_repository
        .add_axis(product_type.id(), draft.id(), other.id())
        .await;
    assert!(matches!(
        add,
        Err(AxisConfigRepositoryError::VersionAlreadySealed)
    ));

    let remove = axis_repository
        .remove_axis(product_type.id(), draft.id(), attribute.id())
        .await;
    assert!(matches!(
        remove,
        Err(AxisConfigRepositoryError::VersionAlreadySealed)
    ));

    let reseal = axis_repository
        .seal_and_publish(product_type.id(), draft.id(), Utc::now())
        .await;
    assert!(matches!(
        reseal,
        Err(AxisConfigRepositoryError::VersionAlreadySealed)
    ));

    product_type_fixtures.cleanup().await.expect("cleanup");
    attribute_fixtures.cleanup().await.expect("cleanup");
}

#[tokio::test]
async fn detach_is_blocked_for_referenced_links() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let product_type_repository = PostgresProductTypeRepository::new(pool.clone());
    let axis_repository = PostgresAxisConfigRepository::new(pool.clone());
    let attribute_repository = PostgresAttributeRepository::new(pool.clone());
    let mut product_type_fixtures =
        ProductTypeFixtures::new(&product_type_repository, pool.clone());
    let mut attribute_fixtures = AttributeFixtures::new(&attribute_repository, pool.clone());

    let product_type = product_type_fixtures
        .create_product_type()
        .await
        .expect("product type creates");
    let (attribute, _ids) = attribute_fixtures
        .create_active_select_attribute()
        .await
        .expect("attribute creates");

    product_type_repository
        .attach_attribute(product_type.id(), attribute.id(), false, false)
        .await
        .expect("attribute attaches");

    let draft = axis_repository
        .create_draft(product_type.id(), Utc::now())
        .await
        .expect("draft creates");
    axis_repository
        .add_axis(product_type.id(), draft.id(), attribute.id())
        .await
        .expect("axis adds");

    // Referenced by a draft: detach is already blocked.
    let detach_draft_ref = product_type_repository
        .detach_attribute(product_type.id(), attribute.id())
        .await;
    assert!(matches!(
        detach_draft_ref,
        Err(ProductTypeRepositoryError::AttributeReferencedByAxisConfig)
    ));

    axis_repository
        .seal_and_publish(product_type.id(), draft.id(), Utc::now())
        .await
        .expect("version seals");

    // Referenced by sealed history: detach stays blocked forever.
    let detach_sealed_ref = product_type_repository
        .detach_attribute(product_type.id(), attribute.id())
        .await;
    assert!(matches!(
        detach_sealed_ref,
        Err(ProductTypeRepositoryError::AttributeReferencedByAxisConfig)
    ));

    product_type_fixtures.cleanup().await.expect("cleanup");
    attribute_fixtures.cleanup().await.expect("cleanup");
}

#[tokio::test]
async fn cross_product_type_version_is_rejected() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let product_type_repository = PostgresProductTypeRepository::new(pool.clone());
    let axis_repository = PostgresAxisConfigRepository::new(pool.clone());
    let read_repository = PostgresProductTypeReadRepository::new(pool.clone());
    let attribute_repository = PostgresAttributeRepository::new(pool.clone());
    let mut product_type_fixtures =
        ProductTypeFixtures::new(&product_type_repository, pool.clone());
    let mut attribute_fixtures = AttributeFixtures::new(&attribute_repository, pool.clone());

    let owner = product_type_fixtures
        .create_product_type()
        .await
        .expect("owner type creates");
    let other_type = product_type_fixtures
        .create_product_type()
        .await
        .expect("other type creates");
    let (attribute, _ids) = attribute_fixtures
        .create_active_select_attribute()
        .await
        .expect("attribute creates");

    // Attribute is linked only to the other type.
    product_type_repository
        .attach_attribute(other_type.id(), attribute.id(), false, false)
        .await
        .expect("attribute attaches to other type");

    let draft = axis_repository
        .create_draft(owner.id(), Utc::now())
        .await
        .expect("draft creates");

    // An attribute linked to a different type cannot be an axis.
    let add_unlinked = axis_repository
        .add_axis(owner.id(), draft.id(), attribute.id())
        .await;
    assert!(matches!(
        add_unlinked,
        Err(AxisConfigRepositoryError::AttributeNotLinked)
    ));

    // The owner's version id must not work under the other type.
    let foreign_draft = axis_repository
        .create_draft(other_type.id(), Utc::now())
        .await
        .expect("other draft creates");

    let add_foreign = axis_repository
        .add_axis(other_type.id(), draft.id(), attribute.id())
        .await;
    assert!(matches!(
        add_foreign,
        Err(AxisConfigRepositoryError::VersionNotFound)
    ));

    let seal_foreign = axis_repository
        .seal_and_publish(other_type.id(), draft.id(), Utc::now())
        .await;
    assert!(matches!(
        seal_foreign,
        Err(AxisConfigRepositoryError::VersionNotFound)
    ));

    // Reads are scoped to the owning product type as well.
    assert!(
        read_repository
            .find_axis_config_version(other_type.id(), draft.id())
            .await
            .expect("foreign version reads")
            .is_none()
    );
    assert!(
        read_repository
            .find_axis_config_version(owner.id(), draft.id())
            .await
            .expect("own version reads")
            .is_some()
    );

    // The untouched foreign draft was not affected.
    assert_eq!(foreign_draft.product_type_id(), other_type.id());

    product_type_fixtures.cleanup().await.expect("cleanup");
    attribute_fixtures.cleanup().await.expect("cleanup");
}

#[tokio::test]
async fn seal_rejects_draft_attribute_and_rolls_back() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let product_type_repository = PostgresProductTypeRepository::new(pool.clone());
    let axis_repository = PostgresAxisConfigRepository::new(pool.clone());
    let read_repository = PostgresProductTypeReadRepository::new(pool.clone());
    let attribute_repository = PostgresAttributeRepository::new(pool.clone());
    let mut product_type_fixtures =
        ProductTypeFixtures::new(&product_type_repository, pool.clone());

    let product_type = product_type_fixtures
        .create_product_type()
        .await
        .expect("product type creates");
    let attribute = create_draft_select_attribute(&attribute_repository).await;

    product_type_repository
        .attach_attribute(product_type.id(), attribute.id(), false, false)
        .await
        .expect("draft attribute attaches");

    let draft = axis_repository
        .create_draft(product_type.id(), Utc::now())
        .await
        .expect("draft creates");
    axis_repository
        .add_axis(product_type.id(), draft.id(), attribute.id())
        .await
        .expect("draft attribute can be added to a draft");

    let failed = axis_repository
        .seal_and_publish(product_type.id(), draft.id(), Utc::now())
        .await;
    assert!(matches!(
        failed,
        Err(AxisConfigRepositoryError::AxisAttributeNotActive)
    ));

    // Atomic rollback: still a draft, pointer untouched.
    let snapshot = read_repository
        .find_axis_config_version(product_type.id(), draft.id())
        .await
        .expect("version reads")
        .expect("version exists");
    assert_eq!(snapshot.status, AxisConfigStatus::Draft);
    assert_eq!(snapshot.attribute_ids, vec![attribute.id()]);
    assert_eq!(
        current_pointer(&product_type_repository, product_type.id()).await,
        None
    );

    // Activating the attribute unblocks sealing.
    let mut stored_attribute = attribute_repository
        .find_by_id(attribute.id())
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

    axis_repository
        .seal_and_publish(product_type.id(), draft.id(), Utc::now())
        .await
        .expect("seal succeeds once attribute is active");

    product_type_fixtures.cleanup().await.expect("cleanup");
    delete_attribute_rows(&pool, attribute.id()).await;
}

#[tokio::test]
async fn seal_rejects_archived_attribute_and_rolls_back() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let product_type_repository = PostgresProductTypeRepository::new(pool.clone());
    let axis_repository = PostgresAxisConfigRepository::new(pool.clone());
    let read_repository = PostgresProductTypeReadRepository::new(pool.clone());
    let attribute_repository = PostgresAttributeRepository::new(pool.clone());
    let mut product_type_fixtures =
        ProductTypeFixtures::new(&product_type_repository, pool.clone());
    let mut attribute_fixtures = AttributeFixtures::new(&attribute_repository, pool.clone());

    let product_type = product_type_fixtures
        .create_product_type()
        .await
        .expect("product type creates");
    let (attribute, _ids) = attribute_fixtures
        .create_active_select_attribute()
        .await
        .expect("attribute creates");

    product_type_repository
        .attach_attribute(product_type.id(), attribute.id(), false, false)
        .await
        .expect("attribute attaches");

    let draft = axis_repository
        .create_draft(product_type.id(), Utc::now())
        .await
        .expect("draft creates");
    axis_repository
        .add_axis(product_type.id(), draft.id(), attribute.id())
        .await
        .expect("axis adds");

    // Archive after the axis was added: sealing must reject.
    let mut stored_attribute = attribute_repository
        .find_by_id(attribute.id())
        .await
        .expect("attribute loads")
        .expect("attribute exists");
    let expected_updated_at = stored_attribute.updated_at();
    stored_attribute
        .archive(Utc::now())
        .expect("attribute archives");
    attribute_repository
        .update(stored_attribute, expected_updated_at)
        .await
        .expect("attribute archive persists");

    let failed = axis_repository
        .seal_and_publish(product_type.id(), draft.id(), Utc::now())
        .await;
    assert!(matches!(
        failed,
        Err(AxisConfigRepositoryError::AxisAttributeNotActive)
    ));

    let snapshot = read_repository
        .find_axis_config_version(product_type.id(), draft.id())
        .await
        .expect("version reads")
        .expect("version exists");
    assert_eq!(snapshot.status, AxisConfigStatus::Draft);
    assert_eq!(
        current_pointer(&product_type_repository, product_type.id()).await,
        None
    );

    product_type_fixtures.cleanup().await.expect("cleanup");
    attribute_fixtures.cleanup().await.expect("cleanup");
}

#[tokio::test]
async fn seal_rejects_select_attribute_without_active_options() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let product_type_repository = PostgresProductTypeRepository::new(pool.clone());
    let axis_repository = PostgresAxisConfigRepository::new(pool.clone());
    let read_repository = PostgresProductTypeReadRepository::new(pool.clone());
    let attribute_repository = PostgresAttributeRepository::new(pool.clone());
    let mut product_type_fixtures =
        ProductTypeFixtures::new(&product_type_repository, pool.clone());
    let mut attribute_fixtures = AttributeFixtures::new(&attribute_repository, pool.clone());

    let product_type = product_type_fixtures
        .create_product_type()
        .await
        .expect("product type creates");
    let (attribute, _ids) = attribute_fixtures
        .create_active_select_attribute()
        .await
        .expect("attribute creates");

    product_type_repository
        .attach_attribute(product_type.id(), attribute.id(), false, false)
        .await
        .expect("attribute attaches");

    let draft = axis_repository
        .create_draft(product_type.id(), Utc::now())
        .await
        .expect("draft creates");
    axis_repository
        .add_axis(product_type.id(), draft.id(), attribute.id())
        .await
        .expect("axis adds");

    // Deactivate every option: the attribute stays active but
    // violates the select activation invariant.
    let mut connection = pool.get().await.expect("pool connection");
    sql_query("UPDATE attribute_options SET is_active = false WHERE attribute_id = $1")
        .bind::<sql_types::Uuid, _>(attribute.id().value())
        .execute(&mut connection)
        .await
        .expect("options deactivate");

    let failed = axis_repository
        .seal_and_publish(product_type.id(), draft.id(), Utc::now())
        .await;
    assert!(matches!(
        failed,
        Err(AxisConfigRepositoryError::AxisAttributeNoActiveOptions)
    ));

    let snapshot = read_repository
        .find_axis_config_version(product_type.id(), draft.id())
        .await
        .expect("version reads")
        .expect("version exists");
    assert_eq!(snapshot.status, AxisConfigStatus::Draft);

    sql_query("UPDATE attribute_options SET is_active = true WHERE attribute_id = $1")
        .bind::<sql_types::Uuid, _>(attribute.id().value())
        .execute(&mut connection)
        .await
        .expect("options reactivate");

    axis_repository
        .seal_and_publish(product_type.id(), draft.id(), Utc::now())
        .await
        .expect("seal succeeds once an option is active");

    product_type_fixtures.cleanup().await.expect("cleanup");
    attribute_fixtures.cleanup().await.expect("cleanup");
}

#[tokio::test]
async fn seal_rejects_non_select_attribute() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let product_type_repository = PostgresProductTypeRepository::new(pool.clone());
    let axis_repository = PostgresAxisConfigRepository::new(pool.clone());
    let attribute_repository = PostgresAttributeRepository::new(pool.clone());
    let mut product_type_fixtures =
        ProductTypeFixtures::new(&product_type_repository, pool.clone());
    let mut attribute_fixtures = AttributeFixtures::new(&attribute_repository, pool.clone());

    let product_type = product_type_fixtures
        .create_product_type()
        .await
        .expect("product type creates");
    let attribute = attribute_fixtures
        .create_active_text_attribute()
        .await
        .expect("active text attribute creates");

    product_type_repository
        .attach_attribute(product_type.id(), attribute.id(), false, false)
        .await
        .expect("attribute attaches");

    let draft = axis_repository
        .create_draft(product_type.id(), Utc::now())
        .await
        .expect("draft creates");

    // The repository only checks the link; select-ness is
    // revalidated at sealing (the use case pre-checks it too).
    axis_repository
        .add_axis(product_type.id(), draft.id(), attribute.id())
        .await
        .expect("axis adds at repository level");

    let failed = axis_repository
        .seal_and_publish(product_type.id(), draft.id(), Utc::now())
        .await;
    assert!(matches!(
        failed,
        Err(AxisConfigRepositoryError::AxisAttributeNotSelect)
    ));

    product_type_fixtures.cleanup().await.expect("cleanup");
    attribute_fixtures.cleanup().await.expect("cleanup");
}

#[tokio::test]
async fn concurrent_seals_exactly_one_wins() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let product_type_repository = PostgresProductTypeRepository::new(pool.clone());
    let axis_repository = Arc::new(PostgresAxisConfigRepository::new(pool.clone()));
    let attribute_repository = PostgresAttributeRepository::new(pool.clone());
    let mut product_type_fixtures =
        ProductTypeFixtures::new(&product_type_repository, pool.clone());
    let mut attribute_fixtures = AttributeFixtures::new(&attribute_repository, pool.clone());

    let product_type = product_type_fixtures
        .create_product_type()
        .await
        .expect("product type creates");
    let (attribute, _ids) = attribute_fixtures
        .create_active_select_attribute()
        .await
        .expect("attribute creates");

    product_type_repository
        .attach_attribute(product_type.id(), attribute.id(), false, false)
        .await
        .expect("attribute attaches");

    let draft = axis_repository
        .create_draft(product_type.id(), Utc::now())
        .await
        .expect("draft creates");
    axis_repository
        .add_axis(product_type.id(), draft.id(), attribute.id())
        .await
        .expect("axis adds");

    let product_type_id = product_type.id();
    let version_id = draft.id();
    let first_repo = Arc::clone(&axis_repository);
    let first = tokio::spawn(async move {
        first_repo
            .seal_and_publish(product_type_id, version_id, Utc::now())
            .await
    });
    let second_repo = Arc::clone(&axis_repository);
    let second = tokio::spawn(async move {
        second_repo
            .seal_and_publish(product_type_id, version_id, Utc::now())
            .await
    });

    let first_result = first.await.expect("first seal task completes");
    let second_result = second.await.expect("second seal task completes");

    let successes = [&first_result, &second_result]
        .iter()
        .filter(|result| result.is_ok())
        .count();
    let already_sealed = [&first_result, &second_result]
        .iter()
        .filter(|result| matches!(result, Err(AxisConfigRepositoryError::VersionAlreadySealed)))
        .count();

    assert_eq!(successes, 1, "exactly one seal must win");
    assert_eq!(
        already_sealed, 1,
        "the loser must observe the sealed version"
    );
    assert_eq!(
        current_pointer(&product_type_repository, product_type.id()).await,
        Some(draft.id().value())
    );

    product_type_fixtures.cleanup().await.expect("cleanup");
    attribute_fixtures.cleanup().await.expect("cleanup");
}

#[tokio::test]
async fn seal_waits_for_attribute_archive_and_then_rejects() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let product_type_repository = PostgresProductTypeRepository::new(pool.clone());
    let axis_repository = PostgresAxisConfigRepository::new(pool.clone());
    let attribute_repository = PostgresAttributeRepository::new(pool.clone());
    let mut product_type_fixtures =
        ProductTypeFixtures::new(&product_type_repository, pool.clone());
    let mut attribute_fixtures = AttributeFixtures::new(&attribute_repository, pool.clone());

    let product_type = product_type_fixtures
        .create_product_type()
        .await
        .expect("product type creates");
    let (attribute, _ids) = attribute_fixtures
        .create_active_select_attribute()
        .await
        .expect("attribute creates");

    product_type_repository
        .attach_attribute(product_type.id(), attribute.id(), false, false)
        .await
        .expect("attribute attaches");

    let draft = axis_repository
        .create_draft(product_type.id(), Utc::now())
        .await
        .expect("draft creates");
    axis_repository
        .add_axis(product_type.id(), draft.id(), attribute.id())
        .await
        .expect("axis adds");

    // Hold the attribute row lock and archive it in an
    // uncommitted transaction: sealing must wait for the
    // attribute lock, then observe the archived status.
    let mut blocker = pool.get().await.expect("blocker connection");
    let blocker_pid = sql_query("SELECT pg_backend_pid() AS pid")
        .get_result::<PidRow>(&mut blocker)
        .await
        .expect("blocker pid loads")
        .pid;
    sql_query("BEGIN")
        .execute(&mut blocker)
        .await
        .expect("blocker begins");
    sql_query("SELECT id FROM attributes WHERE id = $1 FOR UPDATE")
        .bind::<sql_types::Uuid, _>(attribute.id().value())
        .execute(&mut blocker)
        .await
        .expect("attribute row locked");
    sql_query("UPDATE attributes SET status = 'archived' WHERE id = $1")
        .bind::<sql_types::Uuid, _>(attribute.id().value())
        .execute(&mut blocker)
        .await
        .expect("attribute archived in blocker");

    let seal_repository = Arc::new(axis_repository);
    let product_type_id = product_type.id();
    let version_id = draft.id();
    let mut sealing = tokio::spawn(async move {
        seal_repository
            .seal_and_publish(product_type_id, version_id, Utc::now())
            .await
    });

    // Deterministic synchronization via pg_stat_activity, as in
    // the activation suite: prove the seal transaction reached
    // PostgreSQL and is waiting on the attribute row lock.
    let blocked_on_attribute_lock = wait_for_lock_waiter(&pool, blocker_pid, "attributes").await;
    if blocked_on_attribute_lock {
        assert!(
            !sealing.is_finished(),
            "a seal observed waiting on the attribute lock cannot finish before the blocker commits"
        );
    }

    sql_query("COMMIT")
        .execute(&mut blocker)
        .await
        .expect("blocker commits");

    let mut seal_result = None;
    match tokio::time::timeout(Duration::from_secs(15), &mut sealing).await {
        Ok(joined) => seal_result = Some(joined),
        Err(_elapsed) => {
            sealing.abort();
            let _ = (&mut sealing).await;
        }
    }

    let pointer = current_pointer(&product_type_repository, product_type.id()).await;

    product_type_fixtures.cleanup().await.expect("cleanup");
    attribute_fixtures.cleanup().await.expect("cleanup");

    assert!(
        blocked_on_attribute_lock,
        "sealing never reached a Lock wait on the attribute row"
    );
    let result = seal_result
        .expect("sealing completed within the timeout after the blocker commits")
        .expect("sealing task completes")
        .expect_err("sealing an archived axis attribute must fail");
    assert!(
        matches!(result, AxisConfigRepositoryError::AxisAttributeNotActive),
        "expected AxisAttributeNotActive, got {result:?}"
    );
    assert_eq!(
        pointer, None,
        "failed seal must not move the current pointer"
    );
}

// --------------------------------------------------
// Current-pointer invariant (database-level hardening)
// --------------------------------------------------

#[tokio::test]
async fn pointer_to_draft_version_is_rejected_at_commit() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let product_type_repository = PostgresProductTypeRepository::new(pool.clone());
    let axis_repository = PostgresAxisConfigRepository::new(pool.clone());
    let mut product_type_fixtures =
        ProductTypeFixtures::new(&product_type_repository, pool.clone());

    let product_type = product_type_fixtures
        .create_product_type()
        .await
        .expect("product type creates");
    let draft = axis_repository
        .create_draft(product_type.id(), Utc::now())
        .await
        .expect("draft creates");

    // Raw SQL bypasses the application: point the type at its
    // still-draft version. The deferred constraint trigger must
    // reject the commit (the composite FK alone would allow it).
    let mut conn = pool.get().await.expect("pool connection");
    sql_query("BEGIN").execute(&mut conn).await.expect("begin");
    sql_query("UPDATE product_types SET current_axis_config_version_id = $1 WHERE id = $2")
        .bind::<sql_types::Uuid, _>(draft.id().value())
        .bind::<sql_types::Uuid, _>(product_type.id().value())
        .execute(&mut conn)
        .await
        .expect("pointer update runs inside the transaction");
    let commit = sql_query("COMMIT").execute(&mut conn).await;
    assert!(
        commit.is_err(),
        "committing a pointer to a draft version must fail"
    );

    assert_eq!(
        current_pointer(&product_type_repository, product_type.id()).await,
        None,
        "rejected pointer update must not persist"
    );

    product_type_fixtures.cleanup().await.expect("cleanup");
}

#[tokio::test]
async fn seal_and_publish_in_one_transaction_succeeds_in_both_orders() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let product_type_repository = PostgresProductTypeRepository::new(pool.clone());
    let axis_repository = PostgresAxisConfigRepository::new(pool.clone());
    let read_repository = PostgresProductTypeReadRepository::new(pool.clone());
    let mut product_type_fixtures =
        ProductTypeFixtures::new(&product_type_repository, pool.clone());

    // Order 1: seal first, then publish (the application order).
    let first_type = product_type_fixtures
        .create_product_type()
        .await
        .expect("first product type creates");
    let first_draft = axis_repository
        .create_draft(first_type.id(), Utc::now())
        .await
        .expect("first draft creates");

    let mut conn = pool.get().await.expect("pool connection");
    sql_query("BEGIN").execute(&mut conn).await.expect("begin");
    sql_query(
        "UPDATE product_type_axis_config_versions \
         SET status = 'sealed', sealed_at = now() WHERE id = $1",
    )
    .bind::<sql_types::Uuid, _>(first_draft.id().value())
    .execute(&mut conn)
    .await
    .expect("seal update runs");
    sql_query("UPDATE product_types SET current_axis_config_version_id = $1 WHERE id = $2")
        .bind::<sql_types::Uuid, _>(first_draft.id().value())
        .bind::<sql_types::Uuid, _>(first_type.id().value())
        .execute(&mut conn)
        .await
        .expect("pointer update runs");
    sql_query("COMMIT")
        .execute(&mut conn)
        .await
        .expect("seal-then-publish transaction commits");

    let current = read_repository
        .find_current_axis_config(first_type.id())
        .await
        .expect("current reads")
        .expect("current exists after raw seal-and-publish");
    assert_eq!(current.version_id, first_draft.id());

    // Order 2: publish first, then seal, same transaction. The
    // deferred checks only run at commit, when both updates are
    // visible, so this order is equally valid.
    let second_type = product_type_fixtures
        .create_product_type()
        .await
        .expect("second product type creates");
    let second_draft = axis_repository
        .create_draft(second_type.id(), Utc::now())
        .await
        .expect("second draft creates");

    sql_query("BEGIN").execute(&mut conn).await.expect("begin");
    sql_query("UPDATE product_types SET current_axis_config_version_id = $1 WHERE id = $2")
        .bind::<sql_types::Uuid, _>(second_draft.id().value())
        .bind::<sql_types::Uuid, _>(second_type.id().value())
        .execute(&mut conn)
        .await
        .expect("pointer update runs");
    sql_query(
        "UPDATE product_type_axis_config_versions \
         SET status = 'sealed', sealed_at = now() WHERE id = $1",
    )
    .bind::<sql_types::Uuid, _>(second_draft.id().value())
    .execute(&mut conn)
    .await
    .expect("seal update runs");
    sql_query("COMMIT")
        .execute(&mut conn)
        .await
        .expect("publish-then-seal transaction commits");

    let current = read_repository
        .find_current_axis_config(second_type.id())
        .await
        .expect("current reads")
        .expect("current exists after raw publish-then-seal");
    assert_eq!(current.version_id, second_draft.id());

    product_type_fixtures.cleanup().await.expect("cleanup");
}

#[tokio::test]
async fn cross_product_type_pointer_is_rejected() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let product_type_repository = PostgresProductTypeRepository::new(pool.clone());
    let axis_repository = PostgresAxisConfigRepository::new(pool.clone());
    let mut product_type_fixtures =
        ProductTypeFixtures::new(&product_type_repository, pool.clone());

    let owner = product_type_fixtures
        .create_product_type()
        .await
        .expect("owner type creates");
    let other = product_type_fixtures
        .create_product_type()
        .await
        .expect("other type creates");

    let draft = axis_repository
        .create_draft(owner.id(), Utc::now())
        .await
        .expect("draft creates");
    let sealed = axis_repository
        .seal_and_publish(owner.id(), draft.id(), Utc::now())
        .await
        .expect("owner version seals and publishes");

    // Pointing the other type at the owner's sealed version must
    // fail the composite FK at commit.
    let mut conn = pool.get().await.expect("pool connection");
    sql_query("BEGIN").execute(&mut conn).await.expect("begin");
    sql_query("UPDATE product_types SET current_axis_config_version_id = $1 WHERE id = $2")
        .bind::<sql_types::Uuid, _>(sealed.id().value())
        .bind::<sql_types::Uuid, _>(other.id().value())
        .execute(&mut conn)
        .await
        .expect("foreign pointer update runs inside the transaction");
    let commit = sql_query("COMMIT").execute(&mut conn).await;
    assert!(
        commit.is_err(),
        "committing a cross-product-type pointer must fail"
    );

    assert_eq!(
        current_pointer(&product_type_repository, other.id()).await,
        None
    );

    product_type_fixtures.cleanup().await.expect("cleanup");
}

#[tokio::test]
async fn historical_sealed_version_remains_valid_pointer_target() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let product_type_repository = PostgresProductTypeRepository::new(pool.clone());
    let axis_repository = PostgresAxisConfigRepository::new(pool.clone());
    let mut product_type_fixtures =
        ProductTypeFixtures::new(&product_type_repository, pool.clone());

    let product_type = product_type_fixtures
        .create_product_type()
        .await
        .expect("product type creates");

    let first_draft = axis_repository
        .create_draft(product_type.id(), Utc::now())
        .await
        .expect("first draft creates");
    let first_sealed = axis_repository
        .seal_and_publish(product_type.id(), first_draft.id(), Utc::now())
        .await
        .expect("first version seals");

    let second_draft = axis_repository
        .create_draft(product_type.id(), Utc::now())
        .await
        .expect("second draft creates");
    let second_sealed = axis_repository
        .seal_and_publish(product_type.id(), second_draft.id(), Utc::now())
        .await
        .expect("second version seals");

    assert_eq!(
        current_pointer(&product_type_repository, product_type.id()).await,
        Some(second_sealed.id().value())
    );

    // A sealed version can never be unsealed (immutability
    // trigger), so a pointed-at version stays a valid target.
    let unseal = sql_query(
        "UPDATE product_type_axis_config_versions SET status = 'draft', sealed_at = NULL \
         WHERE id = $1",
    )
    .bind::<sql_types::Uuid, _>(second_sealed.id().value())
    .execute(&mut pool.get().await.expect("pool connection"))
    .await;
    assert!(unseal.is_err(), "unsealing a sealed version must fail");

    // Repointing at the older sealed version is valid: sealed
    // history remains a legal pointer target.
    let mut conn = pool.get().await.expect("pool connection");
    sql_query("BEGIN").execute(&mut conn).await.expect("begin");
    sql_query("UPDATE product_types SET current_axis_config_version_id = $1 WHERE id = $2")
        .bind::<sql_types::Uuid, _>(first_sealed.id().value())
        .bind::<sql_types::Uuid, _>(product_type.id().value())
        .execute(&mut conn)
        .await
        .expect("repoint update runs");
    sql_query("COMMIT")
        .execute(&mut conn)
        .await
        .expect("repointing at a historical sealed version commits");

    assert_eq!(
        current_pointer(&product_type_repository, product_type.id()).await,
        Some(first_sealed.id().value())
    );

    product_type_fixtures.cleanup().await.expect("cleanup");
}

#[tokio::test]
async fn pointer_to_draft_then_cleared_in_same_transaction_commits() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let product_type_repository = PostgresProductTypeRepository::new(pool.clone());
    let axis_repository = PostgresAxisConfigRepository::new(pool.clone());
    let mut product_type_fixtures =
        ProductTypeFixtures::new(&product_type_repository, pool.clone());

    let product_type = product_type_fixtures
        .create_product_type()
        .await
        .expect("product type creates");
    let draft = axis_repository
        .create_draft(product_type.id(), Utc::now())
        .await
        .expect("draft creates");

    // The deferred trigger must judge the final persisted row,
    // not the intermediate UPDATE event: pointing at the draft
    // and clearing the pointer again before COMMIT is valid.
    let mut conn = pool.get().await.expect("pool connection");
    sql_query("BEGIN").execute(&mut conn).await.expect("begin");
    sql_query("UPDATE product_types SET current_axis_config_version_id = $1 WHERE id = $2")
        .bind::<sql_types::Uuid, _>(draft.id().value())
        .bind::<sql_types::Uuid, _>(product_type.id().value())
        .execute(&mut conn)
        .await
        .expect("pointer update runs");
    sql_query("UPDATE product_types SET current_axis_config_version_id = NULL WHERE id = $1")
        .bind::<sql_types::Uuid, _>(product_type.id().value())
        .execute(&mut conn)
        .await
        .expect("pointer clear runs");
    sql_query("COMMIT")
        .execute(&mut conn)
        .await
        .expect("transaction ending with a NULL pointer commits");

    assert_eq!(
        current_pointer(&product_type_repository, product_type.id()).await,
        None
    );

    product_type_fixtures.cleanup().await.expect("cleanup");
}

#[tokio::test]
async fn pointer_to_draft_then_replaced_with_sealed_in_same_transaction_commits() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let product_type_repository = PostgresProductTypeRepository::new(pool.clone());
    let axis_repository = PostgresAxisConfigRepository::new(pool.clone());
    let mut product_type_fixtures =
        ProductTypeFixtures::new(&product_type_repository, pool.clone());

    let product_type = product_type_fixtures
        .create_product_type()
        .await
        .expect("product type creates");

    let first_draft = axis_repository
        .create_draft(product_type.id(), Utc::now())
        .await
        .expect("first draft creates");
    let first_sealed = axis_repository
        .seal_and_publish(product_type.id(), first_draft.id(), Utc::now())
        .await
        .expect("first version seals");

    let second_draft = axis_repository
        .create_draft(product_type.id(), Utc::now())
        .await
        .expect("second draft creates");

    // Point at the draft mid-transaction, then replace the
    // pointer with the sealed version before COMMIT: only the
    // final state is judged, so this commits.
    let mut conn = pool.get().await.expect("pool connection");
    sql_query("BEGIN").execute(&mut conn).await.expect("begin");
    sql_query("UPDATE product_types SET current_axis_config_version_id = $1 WHERE id = $2")
        .bind::<sql_types::Uuid, _>(second_draft.id().value())
        .bind::<sql_types::Uuid, _>(product_type.id().value())
        .execute(&mut conn)
        .await
        .expect("pointer update to draft runs");
    sql_query("UPDATE product_types SET current_axis_config_version_id = $1 WHERE id = $2")
        .bind::<sql_types::Uuid, _>(first_sealed.id().value())
        .bind::<sql_types::Uuid, _>(product_type.id().value())
        .execute(&mut conn)
        .await
        .expect("pointer replacement with sealed runs");
    sql_query("COMMIT")
        .execute(&mut conn)
        .await
        .expect("transaction ending on a sealed pointer commits");

    assert_eq!(
        current_pointer(&product_type_repository, product_type.id()).await,
        Some(first_sealed.id().value())
    );

    product_type_fixtures.cleanup().await.expect("cleanup");
}

#[tokio::test]
async fn final_pointer_reset_to_draft_still_fails_at_commit() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let product_type_repository = PostgresProductTypeRepository::new(pool.clone());
    let axis_repository = PostgresAxisConfigRepository::new(pool.clone());
    let mut product_type_fixtures =
        ProductTypeFixtures::new(&product_type_repository, pool.clone());

    let product_type = product_type_fixtures
        .create_product_type()
        .await
        .expect("product type creates");
    let draft = axis_repository
        .create_draft(product_type.id(), Utc::now())
        .await
        .expect("draft creates");

    // Clearing the pointer mid-transaction does not rescue a
    // transaction whose FINAL pointer references the draft:
    // the invariant is judged on the persisted end state.
    let mut conn = pool.get().await.expect("pool connection");
    sql_query("BEGIN").execute(&mut conn).await.expect("begin");
    sql_query("UPDATE product_types SET current_axis_config_version_id = $1 WHERE id = $2")
        .bind::<sql_types::Uuid, _>(draft.id().value())
        .bind::<sql_types::Uuid, _>(product_type.id().value())
        .execute(&mut conn)
        .await
        .expect("first pointer update runs");
    sql_query("UPDATE product_types SET current_axis_config_version_id = NULL WHERE id = $1")
        .bind::<sql_types::Uuid, _>(product_type.id().value())
        .execute(&mut conn)
        .await
        .expect("pointer clear runs");
    sql_query("UPDATE product_types SET current_axis_config_version_id = $1 WHERE id = $2")
        .bind::<sql_types::Uuid, _>(draft.id().value())
        .bind::<sql_types::Uuid, _>(product_type.id().value())
        .execute(&mut conn)
        .await
        .expect("second pointer update runs");
    let commit = sql_query("COMMIT").execute(&mut conn).await;
    assert!(
        commit.is_err(),
        "committing with a final pointer to a draft version must fail"
    );

    assert_eq!(
        current_pointer(&product_type_repository, product_type.id()).await,
        None,
        "rejected transaction must not persist any pointer change"
    );

    product_type_fixtures.cleanup().await.expect("cleanup");
}

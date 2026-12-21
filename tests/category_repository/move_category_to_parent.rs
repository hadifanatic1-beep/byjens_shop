use byjens_shop::features::category::{
    application::{CategoryRepositoryError, ports::CategoryRepository},
    domain::CategoryId,
    infrastructure::PostgresCategoryRepository,
};
use diesel::sql_types::Uuid;

use crate::common::{database, fixtures::CategoryFixtures};
use diesel_async::RunQueryDsl;

#[tokio::test]
async fn should_move_root_category_under_another_category() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let repository = PostgresCategoryRepository::new(pool);
    let mut fixtures = CategoryFixtures::new(&repository);

    // Create the destination parent first.
    let target_parent = fixtures
        .create_category(None)
        .await
        .expect("Failed to create target parent category");

    // Create the category that will be moved.
    let category = fixtures
        .create_category(None)
        .await
        .expect("Failed to create category");

    // Move the category under the target parent.
    let moved_category = repository
        .move_category_to_parent(category.id(), Some(target_parent.id()))
        .await
        .expect("Failed to move category");

    // Verify the returned category.
    assert_eq!(moved_category.id(), category.id());
    assert_eq!(moved_category.parent_id(), Some(target_parent.id()));

    // Verify the persisted category.
    let persisted_category = repository
        .find_by_id(category.id())
        .await
        .expect("Failed to find moved category")
        .expect("Moved category should exist");

    assert_eq!(persisted_category.parent_id(), Some(target_parent.id()));

    fixtures
        .cleanup()
        .await
        .expect("Failed to cleanup test categories");
}

#[tokio::test]
async fn should_move_child_to_root() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let repository = PostgresCategoryRepository::new(pool);

    let mut fixtures = CategoryFixtures::new(&repository);

    let root = fixtures
        .create_category(None)
        .await
        .expect("Failed create root category");

    let child = fixtures
        .create_category(Some(root.id()))
        .await
        .expect("Failed create child category to root");

    let moved_category = repository
        .move_category_to_parent(child.id(), None)
        .await
        .expect("Failed to move child to root");

    assert_eq!(moved_category.id(), child.id());
    assert_eq!(moved_category.parent_id(), None);

    let persisted_category = repository
        .find_by_id(child.id())
        .await
        .expect("Failed find to moved category")
        .expect("Moved category should exist");

    assert_eq!(persisted_category.parent_id(), None);

    fixtures
        .cleanup()
        .await
        .expect("Failed to cleanup test categories");
}

#[tokio::test]
async fn should_move_child_to_another_parent() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");
    let repository = PostgresCategoryRepository::new(pool);

    let mut fixtures = CategoryFixtures::new(&repository);

    // Create the destination parent first.
    let target_parent = fixtures
        .create_category(None)
        .await
        .expect("Failed create target parent category");

    // Create the current parent.
    let source_parent = fixtures.create_category(None).await.expect("Failed");

    // Create a child under the current parent.
    let child = fixtures
        .create_category(Some(source_parent.id()))
        .await
        .expect("Failed to create child category");

    let moved_category = repository
        .move_category_to_parent(child.id(), Some(target_parent.id()))
        .await
        .expect("Failed to move child to another parent");

    assert_eq!(moved_category.parent_id(), Some(target_parent.id()));
    assert_eq!(moved_category.id(), child.id());

    // Verify the persisted category.
    let persisted_category = repository
        .find_by_id(child.id())
        .await
        .expect("Failed to find moved category")
        .expect("Moved category should exist");

    assert_eq!(persisted_category.parent_id(), Some(target_parent.id()));

    fixtures
        .cleanup()
        .await
        .expect("Failed to cleanup test categories");
}

#[tokio::test]
async fn should_return_category_not_found_when_category_does_not_exist() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let repository = PostgresCategoryRepository::new(pool);

    let category_id = CategoryId::new();

    let result = repository.move_category_to_parent(category_id, None).await;

    assert!(matches!(result, Err(CategoryRepositoryError::NotFound)));
}

#[tokio::test]
async fn should_return_parent_not_found_when_target_parent_does_not_exist() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let repository = PostgresCategoryRepository::new(pool);
    let mut fixtures = CategoryFixtures::new(&repository);
    let parent_id = CategoryId::new();

    let child = fixtures
        .create_category(None)
        .await
        .expect("Failed to create child category");

    let result = repository
        .move_category_to_parent(child.id(), Some(parent_id))
        .await;

    assert!(matches!(
        result,
        Err(CategoryRepositoryError::ParentNotFound)
    ));

    fixtures
        .cleanup()
        .await
        .expect("Failed to cleanup test categories");
}

#[tokio::test]
async fn should_return_circular_hierarchy_when_moving_category_to_itself() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to database");

    let repository = PostgresCategoryRepository::new(pool);

    let mut fixtures = CategoryFixtures::new(&repository);

    let category = fixtures
        .create_category(None)
        .await
        .expect("Failed to create category");

    let result = repository
        .move_category_to_parent(category.id(), Some(category.id()))
        .await;

    assert!(matches!(
        result,
        Err(CategoryRepositoryError::CircularHierarchy)
    ));

    fixtures
        .cleanup()
        .await
        .expect("Failed to cleanup test categories");
}

#[tokio::test]
async fn should_return_circular_hierarchy_when_moving_category_under_its_descendant() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to database");

    let repository = PostgresCategoryRepository::new(pool);

    let mut fixtures = CategoryFixtures::new(&repository);

    let root = fixtures
        .create_category(None)
        .await
        .expect("Failed to create root category");

    let child = fixtures
        .create_category(Some(root.id()))
        .await
        .expect("Failed to create child category");

    let grandchild = fixtures
        .create_category(Some(child.id()))
        .await
        .expect("Failed to create grand_child category");

    let result = repository
        .move_category_to_parent(root.id(), Some(grandchild.id()))
        .await;

    assert!(matches!(
        result,
        Err(CategoryRepositoryError::CircularHierarchy)
    ));

    // Verify that the failed operation did not modify the hierarchy.
    let persisted_root = repository
        .find_by_id(root.id())
        .await
        .expect("Failed to find root category")
        .expect("Root category should exist");

    assert_eq!(persisted_root.parent_id(), None);

    let persisted_child = repository
        .find_by_id(child.id())
        .await
        .expect("Failed to find child category")
        .expect("Child category should exist");

    assert_eq!(persisted_child.parent_id(), Some(root.id()));

    let persisted_grandchild = repository
        .find_by_id(grandchild.id())
        .await
        .expect("Failed to find grandchild category")
        .expect("Grandchild category should exist");

    assert_eq!(persisted_grandchild.parent_id(), Some(child.id()));

    fixtures
        .cleanup()
        .await
        .expect("Failed to cleanup test categories");
}

#[tokio::test]
async fn should_return_corrupted_hierarchy_when_existing_cycle_is_detected() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let repository = PostgresCategoryRepository::new(pool.clone());
    let mut fixtures = CategoryFixtures::new(&repository);

    // Create the destination parent first.
    let target_parent = fixtures
        .create_category(None)
        .await
        .expect("Failed to create target parent");

    // Create the category that will be moved.
    let root = fixtures
        .create_category(None)
        .await
        .expect("Failed to create root category");

    let child = fixtures
        .create_category(Some(root.id()))
        .await
        .expect("Failed to create child category");

    // Create an invalid cycle: Root -> Child -> Root.
    let mut connection = pool.get().await.expect("Failed to get database connection");

    diesel::sql_query("UPDATE categories SET parent_id = $1 WHERE id = $2")
        .bind::<Uuid, _>(child.id().value())
        .bind::<Uuid, _>(root.id().value())
        .execute(&mut connection)
        .await
        .expect("Failed to create circular hierarchy");

    drop(connection);

    // Attempt to move Root under Target Parent.
    let result = repository
        .move_category_to_parent(root.id(), Some(target_parent.id()))
        .await;

    // Repair the hierarchy before asserting.
    let mut connection = pool.get().await.expect("Failed to get database connection");

    diesel::sql_query("UPDATE categories SET parent_id = NULL WHERE id = $1")
        .bind::<Uuid, _>(root.id().value())
        .execute(&mut connection)
        .await
        .expect("Failed to repair circular hierarchy");

    drop(connection);

    assert!(matches!(
        result,
        Err(CategoryRepositoryError::CorruptedHierarchy)
    ));

    fixtures
        .cleanup()
        .await
        .expect("Failed to cleanup test categories");
}

#[tokio::test]
async fn should_return_corrupted_hierarchy_when_destination_has_existing_cycle() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let repository = PostgresCategoryRepository::new(pool.clone());
    let mut fixtures = CategoryFixtures::new(&repository);

    let target_parent = fixtures
        .create_category(None)
        .await
        .expect("Failed to create target parent");

    let target_child = fixtures
        .create_category(Some(target_parent.id()))
        .await
        .expect("Failed to create target child");

    let category_to_move = fixtures
        .create_category(None)
        .await
        .expect("Failed to create category to move");

    // Create an invalid cycle in the destination hierarchy.
    let mut connection = pool.get().await.expect("Failed to get database connection");

    diesel::sql_query("UPDATE categories SET parent_id = $1 WHERE id = $2")
        .bind::<Uuid, _>(target_child.id().value())
        .bind::<Uuid, _>(target_parent.id().value())
        .execute(&mut connection)
        .await
        .expect("Failed to create circular hierarchy");

    drop(connection);

    let result = repository
        .move_category_to_parent(category_to_move.id(), Some(target_parent.id()))
        .await;

    // Repair the destination hierarchy before asserting.
    let mut connection = pool.get().await.expect("Failed to get database connection");

    diesel::sql_query("UPDATE categories SET parent_id = NULL WHERE id = $1")
        .bind::<Uuid, _>(target_parent.id().value())
        .execute(&mut connection)
        .await
        .expect("Failed to repair circular hierarchy");

    drop(connection);

    assert!(matches!(
        result,
        Err(CategoryRepositoryError::CorruptedHierarchy)
    ));

    fixtures
        .cleanup()
        .await
        .expect("Failed to cleanup test categories");
}

use crate::common::{database, fixtures::CategoryFixtures};
use byjens_shop::features::category::{
    application::{CategoryRepositoryError, ports::CategoryRepository},
    domain::CategoryId,
    infrastructure::PostgresCategoryRepository,
};
use diesel::{sql_query, sql_types::Uuid};
use diesel_async::RunQueryDsl;

#[tokio::test]
async fn should_find_all_category_trees() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let repository = PostgresCategoryRepository::new(pool);
    let mut fixtures = CategoryFixtures::new(&repository);

    // Create a category hierarchy:
    //
    // Root
    // └── Child
    //     └── Grandchild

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
        .expect("Failed to create grandchild category");

    let categories = repository
        .find_tree_categories(None)
        .await
        .expect("Failed to find category trees");

    let found_ids: Vec<_> = categories.iter().map(|category| category.id()).collect();

    assert!(found_ids.contains(&root.id()));
    assert!(found_ids.contains(&child.id()));
    assert!(found_ids.contains(&grandchild.id()));

    // Every category must have its parent in the result.
    assert!(categories.iter().all(|category| {
        category
            .parent_id()
            .is_none_or(|parent_id| found_ids.contains(&parent_id))
    }));

    fixtures
        .cleanup()
        .await
        .expect("Failed to cleanup test categories");
}

#[tokio::test]
async fn should_find_subtree_when_root_id_is_provided() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let repository = PostgresCategoryRepository::new(pool);
    let mut fixtures = CategoryFixtures::new(&repository);

    // Create two independent category trees:
    //
    // First Root
    // └── First Child
    //     └── First Grandchild
    //
    // Second Root
    // └── Second Child

    let first_root = fixtures
        .create_category(None)
        .await
        .expect("Failed to create first root category");

    let first_child = fixtures
        .create_category(Some(first_root.id()))
        .await
        .expect("Failed to create first child category");

    let first_grandchild = fixtures
        .create_category(Some(first_child.id()))
        .await
        .expect("Failed to create first grandchild category");

    let second_root = fixtures
        .create_category(None)
        .await
        .expect("Failed to create second root category");

    let second_child = fixtures
        .create_category(Some(second_root.id()))
        .await
        .expect("Failed to create second child category");

    let categories = repository
        .find_tree_categories(Some(first_child.id()))
        .await
        .expect("Failed to find category subtree");

    let found_ids: Vec<_> = categories.iter().map(|category| category.id()).collect();

    // The requested category and its descendants must be included.
    assert!(found_ids.contains(&first_child.id()));
    assert!(found_ids.contains(&first_grandchild.id()));

    // The requested category's parent and unrelated branches
    // must not be included.
    assert!(!found_ids.contains(&first_root.id()));
    assert!(!found_ids.contains(&second_root.id()));
    assert!(!found_ids.contains(&second_child.id()));

    fixtures
        .cleanup()
        .await
        .expect("Failed to cleanup test categories");
}

#[tokio::test]
async fn should_return_category_not_found_when_root_id_does_not_exist() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let repository = PostgresCategoryRepository::new(pool);

    let category_id = CategoryId::new();

    let result = repository.find_tree_categories(Some(category_id)).await;

    assert!(matches!(result, Err(CategoryRepositoryError::NotFound)));
}

#[tokio::test]
async fn should_return_corrupted_hierarchy_when_cycle_exists() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let repository = PostgresCategoryRepository::new(pool.clone());
    let mut fixtures = CategoryFixtures::new(&repository);

    // Create:
    //
    // Root
    // └── Child

    let root = fixtures
        .create_category(None)
        .await
        .expect("Failed to create root category");

    let child = fixtures
        .create_category(Some(root.id()))
        .await
        .expect("Failed to create child category");

    // Manually create a circular hierarchy:
    //
    // Root -> Child -> Root

    let mut connection = pool.get().await.expect("Failed to get database connection");

    sql_query("UPDATE categories SET parent_id = $1 WHERE id = $2")
        .bind::<Uuid, _>(child.id().value())
        .bind::<Uuid, _>(root.id().value())
        .execute(&mut connection)
        .await
        .expect("Failed to create circular hierarchy");

    drop(connection);

    // Search from the root to make the cycle reachable.
    let result = repository.find_tree_categories(Some(root.id())).await;

    // Repair the hierarchy before asserting the result.
    let mut connection = pool.get().await.expect("Failed to get database connection");

    sql_query("UPDATE categories SET parent_id = NULL WHERE id = $1")
        .bind::<Uuid, _>(root.id().value())
        .execute(&mut connection)
        .await
        .expect("Failed to repair circular hierarchy");

    drop(connection);

    // Verify that the repository detected the corrupted hierarchy.
    assert!(matches!(
        result,
        Err(CategoryRepositoryError::CorruptedHierarchy)
    ));

    fixtures
        .cleanup()
        .await
        .expect("Failed to cleanup test categories");
}

//! Migration and database-invariant proofs for the Phase D
//! sellable-items migration, run against throwaway scratch
//! databases so the shared test database is untouched:
//!
//! * the migration backfills exactly one product-level item for
//!   every legacy Simple product and one variant-level item for
//!   every legacy variant, and its down/up round-trips cleanly;
//! * the deferred cardinality constraint trigger validates the
//!   final transaction state: intermediate invalid states commit
//!   when the final state is valid, and invalid final states are
//!   rejected at COMMIT with no partial writes;
//! * owner CHECK, partial unique indexes, and foreign keys reject
//!   ownerless, double-owned, shared, duplicate, and dangling
//!   items; cross-product ownership cannot commit;
//! * concurrent transactions cannot produce duplicate or orphaned
//!   sellable items.

use std::{
    env,
    error::Error,
    path::{Path, PathBuf},
    sync::Barrier,
};

use chrono::{DateTime, TimeZone, Utc};
use diesel::{Connection, PgConnection, prelude::*, sql_query, sql_types};
use diesel_migrations::{EmbeddedMigrations, MigrationHarness, embed_migrations};
use uuid::Uuid;

/// The configured test database URL (same source as
/// `tests/common/database.rs`; duplicated here so this binary
/// does not pull in unused common items).
fn test_database_url() -> Result<String, Box<dyn Error + Send + Sync>> {
    dotenvy::dotenv().ok();
    Ok(env::var("TEST_DATABASE_URL")?)
}

const MIGRATIONS: EmbeddedMigrations = embed_migrations!("migrations");

const SELLABLE_MIGRATION_DIR: &str = "2026-12-30-130000_create_sellable_items";

#[derive(Debug, QueryableByName)]
struct ExistsRow {
    #[diesel(sql_type = sql_types::Bool)]
    exists: bool,
}

#[derive(Debug, QueryableByName)]
struct CountRow {
    #[diesel(sql_type = sql_types::BigInt)]
    count: i64,
}

#[derive(Debug, QueryableByName)]
struct CreatedAtRow {
    #[diesel(sql_type = sql_types::Timestamptz)]
    created_at: DateTime<Utc>,
}

/// Replaces the database name in a `postgres://` URL with
/// `database`, keeping user/password/host/port intact.
fn database_url_with_name(base_url: &str, database: &str) -> String {
    match base_url.rsplit_once('/') {
        Some((prefix, _old_name)) => format!("{prefix}/{database}"),
        None => base_url.to_owned(),
    }
}

fn scratch_database_name() -> String {
    format!("byjens_shop_mig_d_{}", Uuid::new_v4().simple())
}

fn create_scratch_database() -> (String, String, PgConnection) {
    let base_url = test_database_url().expect("TEST_DATABASE_URL is set by CI");
    let maintenance_url = database_url_with_name(&base_url, "postgres");
    let name = scratch_database_name();

    let mut maintenance =
        PgConnection::establish(&maintenance_url).expect("maintenance connection establishes");
    sql_query(format!("CREATE DATABASE \"{name}\""))
        .execute(&mut maintenance)
        .expect("scratch database creates");

    let scratch_url = database_url_with_name(&base_url, &name);
    let connection = PgConnection::establish(&scratch_url).expect("scratch connection establishes");
    (name, scratch_url, connection)
}

fn drop_scratch_database(name: &str) {
    let base_url = test_database_url().expect("TEST_DATABASE_URL is set by CI");
    let maintenance_url = database_url_with_name(&base_url, "postgres");
    let Ok(mut maintenance) = PgConnection::establish(&maintenance_url) else {
        return;
    };
    let _ = sql_query(format!("DROP DATABASE IF EXISTS \"{name}\" WITH (FORCE)"))
        .execute(&mut maintenance);
}

/// Splits a `.sql` file into statements on top-level semicolons,
/// respecting single-quoted strings (with `''` escapes),
/// dollar-quoted blocks (`$$...$$`, `$tag$...$tag$`), and `--` line
/// comments. Sufficient for this repository's migration files.
fn split_sql_statements(sql: &str) -> Vec<String> {
    let chars: Vec<char> = sql.chars().collect();
    let mut statements = Vec::new();
    let mut current = String::new();
    let mut i = 0;

    while i < chars.len() {
        let c = chars[i];

        // Line comment: copy through end of line verbatim.
        if c == '-' && chars.get(i + 1) == Some(&'-') {
            while i < chars.len() && chars[i] != '\n' {
                current.push(chars[i]);
                i += 1;
            }
            continue;
        }

        // Single-quoted string literal.
        if c == '\'' {
            current.push(c);
            i += 1;
            while i < chars.len() {
                current.push(chars[i]);
                if chars[i] == '\'' {
                    if chars.get(i + 1) == Some(&'\'') {
                        current.push(chars[i + 1]);
                        i += 2;
                        continue;
                    }
                    i += 1;
                    break;
                }
                i += 1;
            }
            continue;
        }

        // Dollar-quoted block: $tag$ ... $tag$ (tag may be empty).
        if c == '$' {
            let mut j = i + 1;
            while j < chars.len() && (chars[j].is_ascii_alphanumeric() || chars[j] == '_') {
                j += 1;
            }
            if chars.get(j) == Some(&'$') {
                let tag: String = chars[i..=j].iter().collect();
                current.push_str(&tag);
                i = j + 1;
                while i < chars.len() {
                    if chars[i] == '$'
                        && chars.len() >= i + tag.len()
                        && chars[i..i + tag.len()].iter().collect::<String>() == tag
                    {
                        current.push_str(&tag);
                        i += tag.len();
                        break;
                    }
                    current.push(chars[i]);
                    i += 1;
                }
                continue;
            }
        }

        if c == ';' {
            current.push(c);
            i += 1;
            push_statement(&mut statements, &mut current);
            continue;
        }

        current.push(c);
        i += 1;
    }

    push_statement(&mut statements, &mut current);
    statements
}

fn push_statement(statements: &mut Vec<String>, current: &mut String) {
    let statement = current.trim().to_owned();
    // Skip empty statements and comment-only fragments.
    let meaningful = statement
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with("--"))
        .any(|line| line != ";");
    if meaningful {
        statements.push(statement);
    }
    current.clear();
}

fn migration_file(dir: &str, name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("migrations")
        .join(dir)
        .join(name);
    std::fs::read_to_string(&path).expect("migration file reads")
}

/// Executes a `.sql` file statement by statement inside one
/// transaction, mirroring diesel_migrations' per-migration
/// atomicity: any failure rolls the whole file back.
fn run_sql_file_in_transaction(
    conn: &mut PgConnection,
    sql: &str,
) -> Result<(), diesel::result::Error> {
    sql_query("BEGIN").execute(conn)?;
    for statement in split_sql_statements(sql) {
        if let Err(error) = sql_query(&statement).execute(conn) {
            let _ = sql_query("ROLLBACK").execute(conn);
            return Err(error);
        }
    }
    sql_query("COMMIT").execute(conn).map(|_| ())
}

/// Creates a scratch database with every migration applied.
fn scratch_database_fully_migrated() -> (String, String, PgConnection) {
    let (name, url, mut conn) = create_scratch_database();

    conn.run_pending_migrations(MIGRATIONS)
        .expect("all migrations apply to the empty scratch database");

    (name, url, conn)
}

/// Creates a scratch database migrated to just before the
/// sellable-items migration (every later migration reverted
/// newest-first, then the sellable-items migration itself), so
/// legacy products and variants can be seeded against the
/// pre-migration schema.
fn scratch_database_without_sellable_migration() -> (String, PgConnection) {
    let (name, _url, mut conn) = create_scratch_database();

    conn.run_pending_migrations(MIGRATIONS)
        .expect("all migrations apply to the empty scratch database");

    // Revert every migration applied after the sellable-items
    // migration, newest first. diesel_migrations orders migration
    // directories lexicographically, which is also their
    // dependency order.
    let mut later_migrations: Vec<PathBuf> =
        std::fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("migrations"))
            .expect("migrations directory reads")
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .filter(|path| path.is_dir())
            .filter(|path| {
                let name = path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .expect("migration directory name is UTF-8");
                name > SELLABLE_MIGRATION_DIR
            })
            .collect();
    later_migrations.sort();
    later_migrations.reverse();

    for path in later_migrations {
        let down_sql = std::fs::read_to_string(path.join("down.sql")).expect("down.sql reads");
        run_sql_file_in_transaction(&mut conn, &down_sql)
            .expect("post-sellable migration reverts cleanly before sellable items");
    }

    run_sql_file_in_transaction(
        &mut conn,
        &migration_file(SELLABLE_MIGRATION_DIR, "down.sql"),
    )
    .expect("sellable-items down migration reverts to the legacy schema");

    (name, conn)
}

fn table_exists(conn: &mut PgConnection, table: &str) -> bool {
    sql_query(
        "SELECT EXISTS (SELECT 1 FROM information_schema.tables WHERE table_name = $1) AS exists",
    )
    .bind::<sql_types::Text, _>(table.to_owned())
    .get_result::<ExistsRow>(conn)
    .expect("table existence query runs")
    .exists
}

fn execute(conn: &mut PgConnection, sql: &str) -> Result<usize, diesel::result::Error> {
    sql_query(sql).execute(conn)
}

fn begin(conn: &mut PgConnection) {
    execute(conn, "BEGIN").expect("transaction begins");
}

fn rollback(conn: &mut PgConnection) {
    let _ = execute(conn, "ROLLBACK");
}

fn commit(conn: &mut PgConnection) -> Result<usize, diesel::result::Error> {
    execute(conn, "COMMIT")
}

fn count_where(conn: &mut PgConnection, sql: &str, id: Uuid) -> i64 {
    sql_query(sql)
        .bind::<sql_types::Uuid, _>(id)
        .get_result::<CountRow>(conn)
        .expect("count query runs")
        .count
}

fn product_level_item_count(conn: &mut PgConnection, product_id: Uuid) -> i64 {
    count_where(
        conn,
        "SELECT count(*)::BIGINT AS count FROM sellable_items WHERE product_id = $1",
        product_id,
    )
}

fn variant_level_item_count(conn: &mut PgConnection, variant_id: Uuid) -> i64 {
    count_where(
        conn,
        "SELECT count(*)::BIGINT AS count FROM sellable_items WHERE product_variant_id = $1",
        variant_id,
    )
}

fn product_count(conn: &mut PgConnection, product_id: Uuid) -> i64 {
    count_where(
        conn,
        "SELECT count(*)::BIGINT AS count FROM products WHERE id = $1",
        product_id,
    )
}

fn variant_count(conn: &mut PgConnection, variant_id: Uuid) -> i64 {
    count_where(
        conn,
        "SELECT count(*)::BIGINT AS count FROM product_variants WHERE id = $1",
        variant_id,
    )
}

/// Inserts an active product type with a sealed current axis
/// configuration version 1, returning `(type_id, version_id)` so
/// products can satisfy the Phase C binding foreign key.
fn insert_product_type_with_sealed_version(conn: &mut PgConnection) -> (Uuid, Uuid) {
    let type_id = Uuid::new_v4();
    let version_id = Uuid::new_v4();

    sql_query(
        "INSERT INTO product_types (id, code, title_fa, title_en, status, created_at, updated_at) \
         VALUES ($1, $2, 'نوع آزمایشی', 'Test Type', 'active', now(), now())",
    )
    .bind::<sql_types::Uuid, _>(type_id)
    .bind::<sql_types::Text, _>(format!("mig-type-{type_id}"))
    .execute(conn)
    .expect("product type inserts");

    sql_query(
        "INSERT INTO product_type_axis_config_versions \
         (id, product_type_id, version_no, status, created_at, sealed_at) \
         VALUES ($1, $2, 1, 'sealed', now(), now())",
    )
    .bind::<sql_types::Uuid, _>(version_id)
    .bind::<sql_types::Uuid, _>(type_id)
    .execute(conn)
    .expect("sealed axis config version inserts");

    sql_query("UPDATE product_types SET current_axis_config_version_id = $1 WHERE id = $2")
        .bind::<sql_types::Uuid, _>(version_id)
        .bind::<sql_types::Uuid, _>(type_id)
        .execute(conn)
        .expect("current axis config pointer updates");

    (type_id, version_id)
}

fn insert_product(
    conn: &mut PgConnection,
    product_type_id: Uuid,
    version_id: Uuid,
    created_at_literal: &str,
) -> Uuid {
    let product_id = Uuid::new_v4();
    sql_query(format!(
        "INSERT INTO products \
         (id, title_fa, title_en, slug, description, created_at, updated_at, \
          price_minor, currency, stock_quantity, product_type_id, axis_config_version_id) \
         VALUES ($1, 'محصول آزمایشی', 'Test Product', $2, NULL, \
                 TIMESTAMPTZ '{created_at_literal}', TIMESTAMPTZ '{created_at_literal}', \
                 0, 'IRR', 0, $3, $4)"
    ))
    .bind::<sql_types::Uuid, _>(product_id)
    .bind::<sql_types::Text, _>(format!("mig-product-{product_id}"))
    .bind::<sql_types::Uuid, _>(product_type_id)
    .bind::<sql_types::Uuid, _>(version_id)
    .execute(conn)
    .expect("product inserts");
    product_id
}

fn insert_variant(
    conn: &mut PgConnection,
    product_id: Uuid,
    combination_key: &str,
    created_at_literal: &str,
) -> Uuid {
    let variant_id = Uuid::new_v4();
    sql_query(format!(
        "INSERT INTO product_variants \
         (id, product_id, sku, combination_key, price_minor, stock_quantity, created_at, updated_at) \
         VALUES ($1, $2, NULL, $3, 100, 0, \
                 TIMESTAMPTZ '{created_at_literal}', TIMESTAMPTZ '{created_at_literal}')"
    ))
    .bind::<sql_types::Uuid, _>(variant_id)
    .bind::<sql_types::Uuid, _>(product_id)
    .bind::<sql_types::Text, _>(combination_key.to_owned())
    .execute(conn)
    .expect("variant inserts");
    variant_id
}

fn insert_product_item(conn: &mut PgConnection, product_id: Uuid) -> Uuid {
    let item_id = Uuid::new_v4();
    sql_query(
        "INSERT INTO sellable_items (id, product_id, product_variant_id, created_at) \
         VALUES ($1, $2, NULL, now())",
    )
    .bind::<sql_types::Uuid, _>(item_id)
    .bind::<sql_types::Uuid, _>(product_id)
    .execute(conn)
    .expect("product-level sellable item inserts");
    item_id
}

fn insert_variant_item(conn: &mut PgConnection, variant_id: Uuid) -> Uuid {
    let item_id = Uuid::new_v4();
    sql_query(
        "INSERT INTO sellable_items (id, product_id, product_variant_id, created_at) \
         VALUES ($1, NULL, $2, now())",
    )
    .bind::<sql_types::Uuid, _>(item_id)
    .bind::<sql_types::Uuid, _>(variant_id)
    .execute(conn)
    .expect("variant-level sellable item inserts");
    item_id
}

/// Seeds a committed Simple product with its product-level item
/// and returns `(product_id, item_id)`.
fn seed_simple_product(conn: &mut PgConnection, type_id: Uuid, version_id: Uuid) -> (Uuid, Uuid) {
    begin(conn);
    let product_id = insert_product(conn, type_id, version_id, "2026-01-01T00:00:00Z");
    let item_id = insert_product_item(conn, product_id);
    commit(conn).expect("simple product seed commits");
    (product_id, item_id)
}

/// Seeds a committed Variable product with one variant and its
/// items, returning `(product_id, variant_id, variant_item_id)`.
fn seed_variable_product(
    conn: &mut PgConnection,
    type_id: Uuid,
    version_id: Uuid,
) -> (Uuid, Uuid, Uuid) {
    begin(conn);
    let product_id = insert_product(conn, type_id, version_id, "2026-01-01T00:00:00Z");
    let variant_id = insert_variant(conn, product_id, "seed:variant", "2026-01-01T00:00:00Z");
    let item_id = insert_variant_item(conn, variant_id);
    commit(conn).expect("variable product seed commits");
    (product_id, variant_id, item_id)
}

#[test]
fn migration_backfills_sellable_items_for_legacy_products_and_variants() {
    let (name, mut conn) = scratch_database_without_sellable_migration();

    assert!(
        !table_exists(&mut conn, "sellable_items"),
        "sellable_items must not exist before the migration"
    );

    let (type_id, version_id) = insert_product_type_with_sealed_version(&mut conn);

    // Legacy Simple product and legacy Variable product with two
    // variants, all with distinct creation timestamps.
    let simple_product = insert_product(&mut conn, type_id, version_id, "2026-01-01T00:00:00Z");
    let variable_product = insert_product(&mut conn, type_id, version_id, "2026-01-02T00:00:00Z");
    let first_variant = insert_variant(
        &mut conn,
        variable_product,
        "legacy:first",
        "2026-01-03T00:00:00Z",
    );
    let second_variant = insert_variant(
        &mut conn,
        variable_product,
        "legacy:second",
        "2026-01-04T00:00:00Z",
    );

    run_sql_file_in_transaction(&mut conn, &migration_file(SELLABLE_MIGRATION_DIR, "up.sql"))
        .expect("sellable-items migration applies to legacy data");

    assert!(table_exists(&mut conn, "sellable_items"));

    assert_eq!(product_level_item_count(&mut conn, simple_product), 1);
    assert_eq!(product_level_item_count(&mut conn, variable_product), 0);
    assert_eq!(variant_level_item_count(&mut conn, first_variant), 1);
    assert_eq!(variant_level_item_count(&mut conn, second_variant), 1);

    // Backfilled items carry their owner's creation timestamp.
    let simple_item_created_at =
        sql_query("SELECT created_at FROM sellable_items WHERE product_id = $1")
            .bind::<sql_types::Uuid, _>(simple_product)
            .get_result::<CreatedAtRow>(&mut conn)
            .expect("simple product item reads")
            .created_at;
    assert_eq!(
        simple_item_created_at,
        Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0)
            .single()
            .expect("valid timestamp")
    );

    let variant_item_created_at =
        sql_query("SELECT created_at FROM sellable_items WHERE product_variant_id = $1")
            .bind::<sql_types::Uuid, _>(second_variant)
            .get_result::<CreatedAtRow>(&mut conn)
            .expect("variant item reads")
            .created_at;
    assert_eq!(
        variant_item_created_at,
        Utc.with_ymd_and_hms(2026, 1, 4, 0, 0, 0)
            .single()
            .expect("valid timestamp")
    );

    // Down removes the table entirely; up again backfills afresh.
    run_sql_file_in_transaction(
        &mut conn,
        &migration_file(SELLABLE_MIGRATION_DIR, "down.sql"),
    )
    .expect("sellable-items down migration reverts cleanly");
    assert!(!table_exists(&mut conn, "sellable_items"));
    assert_eq!(product_count(&mut conn, simple_product), 1);

    run_sql_file_in_transaction(&mut conn, &migration_file(SELLABLE_MIGRATION_DIR, "up.sql"))
        .expect("sellable-items migration re-applies after down");
    assert_eq!(product_level_item_count(&mut conn, simple_product), 1);
    assert_eq!(variant_level_item_count(&mut conn, first_variant), 1);

    drop_scratch_database(&name);
}

#[test]
fn deferred_trigger_rejects_simple_product_without_item_at_commit() {
    let (name, _url, mut conn) = scratch_database_fully_migrated();
    let (type_id, version_id) = insert_product_type_with_sealed_version(&mut conn);

    begin(&mut conn);
    let product_id = insert_product(&mut conn, type_id, version_id, "2026-01-01T00:00:00Z");

    let commit_result = commit(&mut conn);
    assert!(
        commit_result.is_err(),
        "committing a Simple product without a sellable item must fail"
    );

    assert_eq!(
        product_count(&mut conn, product_id),
        0,
        "failed commit must leave no partial writes"
    );

    drop_scratch_database(&name);
}

#[test]
fn deferred_trigger_allows_intermediate_invalid_state_when_final_state_valid() {
    let (name, _url, mut conn) = scratch_database_fully_migrated();
    let (type_id, version_id) = insert_product_type_with_sealed_version(&mut conn);

    // Product first, item second: the intermediate state (product
    // without item) is invalid but never committed.
    begin(&mut conn);
    let product_id = insert_product(&mut conn, type_id, version_id, "2026-01-01T00:00:00Z");
    let item_id = insert_product_item(&mut conn, product_id);
    commit(&mut conn).expect("valid final state commits");

    assert_eq!(product_level_item_count(&mut conn, product_id), 1);
    assert_eq!(
        sql_query(
            "SELECT count(*)::BIGINT AS count FROM sellable_items WHERE id = $1 AND product_id = $2",
        )
        .bind::<sql_types::Uuid, _>(item_id)
        .bind::<sql_types::Uuid, _>(product_id)
        .get_result::<CountRow>(&mut conn)
        .expect("item reads")
        .count,
        1
    );

    // Simple -> Variable transition in one transaction: delete
    // the product-level item, insert variant and its item.
    begin(&mut conn);
    execute(
        &mut conn,
        &format!("DELETE FROM sellable_items WHERE id = '{item_id}'"),
    )
    .expect("product-level item deletes");
    let variant_id = insert_variant(
        &mut conn,
        product_id,
        "transition:variant",
        "2026-01-05T00:00:00Z",
    );
    insert_variant_item(&mut conn, variant_id);
    commit(&mut conn).expect("transition commits with valid final state");

    assert_eq!(product_level_item_count(&mut conn, product_id), 0);
    assert_eq!(variant_level_item_count(&mut conn, variant_id), 1);

    drop_scratch_database(&name);
}

#[test]
fn deferred_trigger_rejects_variable_product_with_product_level_item() {
    let (name, _url, mut conn) = scratch_database_fully_migrated();
    let (type_id, version_id) = insert_product_type_with_sealed_version(&mut conn);

    begin(&mut conn);
    let product_id = insert_product(&mut conn, type_id, version_id, "2026-01-01T00:00:00Z");
    let variant_id = insert_variant(
        &mut conn,
        product_id,
        "variable:variant",
        "2026-01-01T00:00:00Z",
    );
    insert_variant_item(&mut conn, variant_id);
    insert_product_item(&mut conn, product_id);

    assert!(
        commit(&mut conn).is_err(),
        "Variable product with a product-level item must not commit"
    );
    assert_eq!(product_count(&mut conn, product_id), 0);

    drop_scratch_database(&name);
}

#[test]
fn deferred_trigger_rejects_variant_without_item() {
    let (name, _url, mut conn) = scratch_database_fully_migrated();
    let (type_id, version_id) = insert_product_type_with_sealed_version(&mut conn);

    // Variant with no item at all.
    begin(&mut conn);
    let product_id = insert_product(&mut conn, type_id, version_id, "2026-01-01T00:00:00Z");
    insert_variant(
        &mut conn,
        product_id,
        "orphan:variant",
        "2026-01-01T00:00:00Z",
    );

    assert!(
        commit(&mut conn).is_err(),
        "a variant without a sellable item must not commit"
    );
    assert_eq!(product_count(&mut conn, product_id), 0);

    // Variant with only a product-level item (the pre-transition
    // shape) is equally invalid.
    begin(&mut conn);
    let second_product = insert_product(&mut conn, type_id, version_id, "2026-01-01T00:00:00Z");
    insert_variant(
        &mut conn,
        second_product,
        "orphan:second",
        "2026-01-01T00:00:00Z",
    );
    insert_product_item(&mut conn, second_product);

    assert!(
        commit(&mut conn).is_err(),
        "Variable product keeping its product-level item must not commit"
    );
    assert_eq!(product_count(&mut conn, second_product), 0);

    drop_scratch_database(&name);
}

#[test]
fn duplicate_items_per_owner_are_rejected() {
    let (name, _url, mut conn) = scratch_database_fully_migrated();
    let (type_id, version_id) = insert_product_type_with_sealed_version(&mut conn);

    // Two product-level items for one product: the partial unique
    // index rejects the second insert inside the transaction.
    begin(&mut conn);
    let product_id = insert_product(&mut conn, type_id, version_id, "2026-01-01T00:00:00Z");
    insert_product_item(&mut conn, product_id);

    let second_item = Uuid::new_v4();
    let duplicate = sql_query(
        "INSERT INTO sellable_items (id, product_id, product_variant_id, created_at) \
         VALUES ($1, $2, NULL, now())",
    )
    .bind::<sql_types::Uuid, _>(second_item)
    .bind::<sql_types::Uuid, _>(product_id)
    .execute(&mut conn);

    assert!(
        duplicate.is_err(),
        "a second product-level item for the same product must be rejected"
    );
    rollback(&mut conn);
    assert_eq!(product_count(&mut conn, product_id), 0);

    // Two variant-level items for one variant, against committed
    // state.
    let (_product_id, variant_id, _item_id) = seed_variable_product(&mut conn, type_id, version_id);

    let duplicate_variant_item = Uuid::new_v4();
    let duplicate = sql_query(
        "INSERT INTO sellable_items (id, product_id, product_variant_id, created_at) \
         VALUES ($1, NULL, $2, now())",
    )
    .bind::<sql_types::Uuid, _>(duplicate_variant_item)
    .bind::<sql_types::Uuid, _>(variant_id)
    .execute(&mut conn);

    assert!(
        duplicate.is_err(),
        "a second variant-level item for the same variant must be rejected"
    );
    assert_eq!(variant_level_item_count(&mut conn, variant_id), 1);

    drop_scratch_database(&name);
}

#[test]
fn owner_check_and_foreign_keys_are_enforced() {
    let (name, _url, mut conn) = scratch_database_fully_migrated();
    let (type_id, version_id) = insert_product_type_with_sealed_version(&mut conn);
    let (product_id, _item_id) = seed_simple_product(&mut conn, type_id, version_id);
    let (_variable_product_id, variant_id, _variant_item_id) =
        seed_variable_product(&mut conn, type_id, version_id);

    // No owner at all.
    let no_owner = sql_query(
        "INSERT INTO sellable_items (id, product_id, product_variant_id, created_at) \
         VALUES ($1, NULL, NULL, now())",
    )
    .bind::<sql_types::Uuid, _>(Uuid::new_v4())
    .execute(&mut conn);
    assert!(no_owner.is_err(), "an item with no owner must be rejected");

    // Both owners set.
    let both_owners = sql_query(
        "INSERT INTO sellable_items (id, product_id, product_variant_id, created_at) \
         VALUES ($1, $2, $3, now())",
    )
    .bind::<sql_types::Uuid, _>(Uuid::new_v4())
    .bind::<sql_types::Uuid, _>(product_id)
    .bind::<sql_types::Uuid, _>(variant_id)
    .execute(&mut conn);
    assert!(
        both_owners.is_err(),
        "an item with two owners must be rejected"
    );

    // Dangling product owner.
    let dangling_product = sql_query(
        "INSERT INTO sellable_items (id, product_id, product_variant_id, created_at) \
         VALUES ($1, $2, NULL, now())",
    )
    .bind::<sql_types::Uuid, _>(Uuid::new_v4())
    .bind::<sql_types::Uuid, _>(Uuid::new_v4())
    .execute(&mut conn);
    assert!(
        dangling_product.is_err(),
        "an item for a nonexistent product must be rejected"
    );

    // Dangling variant owner.
    let dangling_variant = sql_query(
        "INSERT INTO sellable_items (id, product_id, product_variant_id, created_at) \
         VALUES ($1, NULL, $2, now())",
    )
    .bind::<sql_types::Uuid, _>(Uuid::new_v4())
    .bind::<sql_types::Uuid, _>(Uuid::new_v4())
    .execute(&mut conn);
    assert!(
        dangling_variant.is_err(),
        "an item for a nonexistent variant must be rejected"
    );

    drop_scratch_database(&name);
}

#[test]
fn deleting_last_variant_without_product_item_is_rejected_at_commit() {
    let (name, _url, mut conn) = scratch_database_fully_migrated();
    let (type_id, version_id) = insert_product_type_with_sealed_version(&mut conn);
    let (product_id, variant_id, _item_id) = seed_variable_product(&mut conn, type_id, version_id);

    // Deleting the only variant (its item cascades) leaves a
    // Simple product without an item: commit must fail and the
    // variant must survive.
    begin(&mut conn);
    sql_query("DELETE FROM product_variants WHERE id = $1")
        .bind::<sql_types::Uuid, _>(variant_id)
        .execute(&mut conn)
        .expect("variant deletes inside the transaction");

    assert!(
        commit(&mut conn).is_err(),
        "returning to Simple without a product-level item must not commit"
    );
    assert_eq!(
        variant_count(&mut conn, variant_id),
        1,
        "rejected transition leaves no partial writes"
    );

    // The same transition plus a fresh product-level item commits.
    begin(&mut conn);
    sql_query("DELETE FROM product_variants WHERE id = $1")
        .bind::<sql_types::Uuid, _>(variant_id)
        .execute(&mut conn)
        .expect("variant deletes inside the transaction");
    insert_product_item(&mut conn, product_id);
    commit(&mut conn).expect("transition with product-level item commits");

    assert_eq!(variant_count(&mut conn, variant_id), 0);
    assert_eq!(product_level_item_count(&mut conn, product_id), 1);

    drop_scratch_database(&name);
}

#[test]
fn owner_change_between_variants_requires_consistent_final_state() {
    let (name, _url, mut conn) = scratch_database_fully_migrated();
    let (type_id, version_id) = insert_product_type_with_sealed_version(&mut conn);

    begin(&mut conn);
    let product_id = insert_product(&mut conn, type_id, version_id, "2026-01-01T00:00:00Z");
    let first_variant =
        insert_variant(&mut conn, product_id, "owner:first", "2026-01-01T00:00:00Z");
    let second_variant = insert_variant(
        &mut conn,
        product_id,
        "owner:second",
        "2026-01-01T00:00:00Z",
    );
    let first_item = insert_variant_item(&mut conn, first_variant);
    let second_item = insert_variant_item(&mut conn, second_variant);
    commit(&mut conn).expect("seed commits");

    // Moving the first variant's item to the second variant
    // leaves the first without one.
    begin(&mut conn);
    sql_query("DELETE FROM sellable_items WHERE id = $1")
        .bind::<sql_types::Uuid, _>(second_item)
        .execute(&mut conn)
        .expect("second item deletes");
    sql_query("UPDATE sellable_items SET product_variant_id = $1 WHERE id = $2")
        .bind::<sql_types::Uuid, _>(second_variant)
        .bind::<sql_types::Uuid, _>(first_item)
        .execute(&mut conn)
        .expect("item owner updates");

    assert!(
        commit(&mut conn).is_err(),
        "owner change that orphans a variant must not commit"
    );
    assert_eq!(variant_level_item_count(&mut conn, first_variant), 1);
    assert_eq!(variant_level_item_count(&mut conn, second_variant), 1);

    // A consistent reshuffle (move one item over, insert the
    // missing item) commits.
    begin(&mut conn);
    sql_query("DELETE FROM sellable_items WHERE id = $1")
        .bind::<sql_types::Uuid, _>(second_item)
        .execute(&mut conn)
        .expect("second item deletes");
    sql_query("UPDATE sellable_items SET product_variant_id = $1 WHERE id = $2")
        .bind::<sql_types::Uuid, _>(second_variant)
        .bind::<sql_types::Uuid, _>(first_item)
        .execute(&mut conn)
        .expect("item owner updates");
    insert_variant_item(&mut conn, first_variant);
    commit(&mut conn).expect("consistent owner reshuffle commits");

    assert_eq!(variant_level_item_count(&mut conn, first_variant), 1);
    assert_eq!(variant_level_item_count(&mut conn, second_variant), 1);

    drop_scratch_database(&name);
}

#[test]
fn cross_product_ownership_is_rejected() {
    let (name, _url, mut conn) = scratch_database_fully_migrated();
    let (type_id, version_id) = insert_product_type_with_sealed_version(&mut conn);
    let (first_product, first_item) = seed_simple_product(&mut conn, type_id, version_id);
    let (_second_product, second_variant, second_item) =
        seed_variable_product(&mut conn, type_id, version_id);

    // Reassigning the first product's item to the second
    // product's variant would orphan the first product (Simple
    // without an item): the deferred trigger rejects the commit.
    begin(&mut conn);
    sql_query("DELETE FROM sellable_items WHERE id = $1")
        .bind::<sql_types::Uuid, _>(second_item)
        .execute(&mut conn)
        .expect("second product's variant item deletes");
    sql_query("UPDATE sellable_items SET product_id = NULL, product_variant_id = $1 WHERE id = $2")
        .bind::<sql_types::Uuid, _>(second_variant)
        .bind::<sql_types::Uuid, _>(first_item)
        .execute(&mut conn)
        .expect("item owner updates across products");

    assert!(
        commit(&mut conn).is_err(),
        "an item cannot satisfy two different products at once"
    );

    assert_eq!(product_level_item_count(&mut conn, first_product), 1);
    assert_eq!(variant_level_item_count(&mut conn, second_variant), 1);

    drop_scratch_database(&name);
}

fn concurrent_first_variant_transaction(
    url: &str,
    product_id: Uuid,
    variant_id: Uuid,
    combination_key: &str,
    barrier: &Barrier,
) -> Result<(), String> {
    let mut conn = PgConnection::establish(url).map_err(|error| error.to_string())?;

    sql_query("BEGIN")
        .execute(&mut conn)
        .map_err(|error| error.to_string())?;

    // Start both transactions before either takes the product
    // row lock, so the lock (not timing) decides serialization.
    barrier.wait();

    let run = |conn: &mut PgConnection| -> Result<(), diesel::result::Error> {
        sql_query("SELECT id FROM products WHERE id = $1 FOR UPDATE")
            .bind::<sql_types::Uuid, _>(product_id)
            .execute(conn)?;

        sql_query(
            "INSERT INTO product_variants \
             (id, product_id, sku, combination_key, price_minor, stock_quantity, created_at, updated_at) \
             VALUES ($1, $2, NULL, $3, 100, 0, now(), now())",
        )
        .bind::<sql_types::Uuid, _>(variant_id)
        .bind::<sql_types::Uuid, _>(product_id)
        .bind::<sql_types::Text, _>(combination_key.to_owned())
        .execute(conn)?;

        sql_query(
            "INSERT INTO sellable_items (id, product_id, product_variant_id, created_at) \
             VALUES ($1, NULL, $2, now())",
        )
        .bind::<sql_types::Uuid, _>(Uuid::new_v4())
        .bind::<sql_types::Uuid, _>(variant_id)
        .execute(conn)?;

        sql_query("DELETE FROM sellable_items WHERE product_id = $1")
            .bind::<sql_types::Uuid, _>(product_id)
            .execute(conn)?;

        Ok(())
    };

    if let Err(error) = run(&mut conn) {
        let _ = sql_query("ROLLBACK").execute(&mut conn);
        return Err(error.to_string());
    }

    sql_query("COMMIT")
        .execute(&mut conn)
        .map(|_| ())
        .map_err(|error| error.to_string())
}

#[test]
fn concurrent_first_variant_transactions_leave_valid_cardinality() {
    let (name, url, mut conn) = scratch_database_fully_migrated();
    let (type_id, version_id) = insert_product_type_with_sealed_version(&mut conn);
    let (product_id, _item_id) = seed_simple_product(&mut conn, type_id, version_id);

    let barrier = Barrier::new(2);
    let first_variant_id = Uuid::new_v4();
    let second_variant_id = Uuid::new_v4();

    std::thread::scope(|scope| {
        let first = scope.spawn(|| {
            concurrent_first_variant_transaction(
                &url,
                product_id,
                first_variant_id,
                "concurrent:first",
                &barrier,
            )
        });
        let second = scope.spawn(|| {
            concurrent_first_variant_transaction(
                &url,
                product_id,
                second_variant_id,
                "concurrent:second",
                &barrier,
            )
        });

        first
            .join()
            .expect("first thread finishes")
            .expect("first concurrent transaction commits");
        second
            .join()
            .expect("second thread finishes")
            .expect("second concurrent transaction commits");
    });

    assert_eq!(product_level_item_count(&mut conn, product_id), 0);
    assert_eq!(variant_level_item_count(&mut conn, first_variant_id), 1);
    assert_eq!(variant_level_item_count(&mut conn, second_variant_id), 1);

    drop_scratch_database(&name);
}

fn concurrent_product_item_replacement_transaction(
    url: &str,
    product_id: Uuid,
    new_item_id: Uuid,
    barrier: &Barrier,
    delete_existing: bool,
) -> Result<(), String> {
    let mut conn = PgConnection::establish(url).map_err(|error| error.to_string())?;

    sql_query("BEGIN")
        .execute(&mut conn)
        .map_err(|error| error.to_string())?;

    // Start both transactions before either writes, so the race
    // is decided by the unique index and deferred trigger under
    // real concurrency rather than by statement timing. The
    // barrier is only ever waited on here, never after a write,
    // so a statement error can never leave the peer waiting.
    barrier.wait();

    let run = |conn: &mut PgConnection| -> Result<(), diesel::result::Error> {
        if delete_existing {
            sql_query("DELETE FROM sellable_items WHERE product_id = $1")
                .bind::<sql_types::Uuid, _>(product_id)
                .execute(conn)?;
        }

        sql_query(
            "INSERT INTO sellable_items (id, product_id, product_variant_id, created_at) \
             VALUES ($1, $2, NULL, now())",
        )
        .bind::<sql_types::Uuid, _>(new_item_id)
        .bind::<sql_types::Uuid, _>(product_id)
        .execute(conn)?;

        Ok(())
    };

    match run(&mut conn) {
        Ok(()) => sql_query("COMMIT")
            .execute(&mut conn)
            .map(|_| ())
            .map_err(|error| error.to_string()),
        Err(error) => {
            let _ = sql_query("ROLLBACK").execute(&mut conn);
            Err(error.to_string())
        }
    }
}

#[test]
fn concurrent_duplicate_product_items_exactly_one_wins() {
    let (name, url, mut conn) = scratch_database_fully_migrated();
    let (type_id, version_id) = insert_product_type_with_sealed_version(&mut conn);
    let (product_id, _item_id) = seed_simple_product(&mut conn, type_id, version_id);

    let barrier = Barrier::new(2);

    std::thread::scope(|scope| {
        let replacer = scope.spawn(|| {
            concurrent_product_item_replacement_transaction(
                &url,
                product_id,
                Uuid::new_v4(),
                &barrier,
                true,
            )
        });
        let inserter = scope.spawn(|| {
            concurrent_product_item_replacement_transaction(
                &url,
                product_id,
                Uuid::new_v4(),
                &barrier,
                false,
            )
        });

        let replacer_result = replacer.join().expect("replacer thread finishes");
        let inserter_result = inserter.join().expect("inserter thread finishes");

        let successes = [replacer_result.is_ok(), inserter_result.is_ok()]
            .iter()
            .filter(|ok| **ok)
            .count();
        assert_eq!(
            successes, 1,
            "exactly one racing transaction may commit a product-level item \
             (replacer: {replacer_result:?}, inserter: {inserter_result:?})"
        );
    });

    assert_eq!(
        product_level_item_count(&mut conn, product_id),
        1,
        "the product ends with exactly one product-level item"
    );

    drop_scratch_database(&name);
}

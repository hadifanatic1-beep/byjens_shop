//! Migration-level proofs for the Phase C product binding
//! migration, run against throwaway scratch databases so the shared
//! test database (already migrated by CI) is untouched:
//!
//! * legacy validation runs before any DDL: if any product type that
//!   has products lacks a current sealed axis config version, the
//!   migration aborts, names the offending product types, and leaves
//!   no column, constraint, or trigger behind;
//! * valid legacy data backfills every product with its product
//!   type's current sealed version, the binding column becomes NOT
//!   NULL, and the composite FK and sealed-ness trigger are in place:
//!   a raw insert of a draft-bound product is rejected at commit and a
//!   bound version can no longer be deleted.

use std::{
    env,
    error::Error,
    path::{Path, PathBuf},
};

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

const PHASE_C_MIGRATION_DIR: &str = "2026-12-30-120000_bind_products_to_axis_config_version";

#[derive(Debug, QueryableByName)]
struct ExistsRow {
    #[diesel(sql_type = sql_types::Bool)]
    exists: bool,
}

#[derive(Debug, QueryableByName)]
struct ScalarUuidRow {
    #[diesel(sql_type = sql_types::Uuid)]
    value: Uuid,
}

#[derive(Debug, QueryableByName)]
struct ScalarTextRow {
    #[diesel(sql_type = sql_types::Text)]
    value: String,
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
    format!("byjens_shop_mig_c_{}", Uuid::new_v4().simple())
}

fn create_scratch_database() -> (String, PgConnection) {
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
    (name, connection)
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

fn migration_file(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("migrations")
        .join(PHASE_C_MIGRATION_DIR)
        .join(name);
    std::fs::read_to_string(&path).expect("migration file reads")
}

/// Applies every migration (including Phase C) to a scratch
/// database via the embedded migration harness, then reverts
/// the migrations applied after Phase C (newest first, with
/// their down.sql files — the Phase D sellable-items migration
/// must go first because its deferred cardinality trigger would
/// otherwise reject the legacy product inserts below), and
/// finally Phase C itself so legacy rows can be seeded against
/// the pre-Phase-C schema.
fn scratch_database_without_phase_c() -> (String, PgConnection) {
    let (name, mut conn) = create_scratch_database();

    conn.run_pending_migrations(MIGRATIONS)
        .expect("all migrations apply to the empty scratch database");

    // Revert every migration applied after Phase C, newest first.
    // diesel_migrations orders migration directories
    // lexicographically, which is also their dependency order.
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
                name > PHASE_C_MIGRATION_DIR
            })
            .collect();
    later_migrations.sort();
    later_migrations.reverse();

    for path in later_migrations {
        let down_sql = std::fs::read_to_string(path.join("down.sql")).expect("down.sql reads");
        run_sql_file_in_transaction(&mut conn, &down_sql)
            .expect("post-Phase-C migration reverts cleanly before Phase C");
    }

    run_sql_file_in_transaction(&mut conn, &migration_file("down.sql"))
        .expect("Phase C down migration reverts to the pre-Phase-C schema");

    (name, conn)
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

fn insert_legacy_product_type(conn: &mut PgConnection) -> Uuid {
    let id = Uuid::new_v4();
    sql_query(
        "INSERT INTO product_types (id, code, title_fa, title_en, status, created_at, updated_at) \
         VALUES ($1, $2, 'نوع آزمایشی', 'Legacy Type', 'active', now(), now())",
    )
    .bind::<sql_types::Uuid, _>(id)
    .bind::<sql_types::Text, _>(format!("mig-type-{id}"))
    .execute(conn)
    .expect("legacy product type inserts");
    id
}

/// Inserts an axis config version directly. `status` is 'draft' or
/// 'sealed'; a sealed version gets `sealed_at`.
fn insert_axis_config_version(
    conn: &mut PgConnection,
    product_type_id: Uuid,
    version_no: i32,
    status: &str,
) -> Uuid {
    let id = Uuid::new_v4();
    sql_query(
        "INSERT INTO product_type_axis_config_versions \
         (id, product_type_id, version_no, status, created_at, sealed_at) \
         VALUES ($1, $2, $3, $4, now(), CASE WHEN $4 = 'sealed' THEN now() ELSE NULL END)",
    )
    .bind::<sql_types::Uuid, _>(id)
    .bind::<sql_types::Uuid, _>(product_type_id)
    .bind::<sql_types::Int4, _>(version_no)
    .bind::<sql_types::Text, _>(status.to_owned())
    .execute(conn)
    .expect("axis config version inserts");
    id
}

fn set_current_axis_config_version(
    conn: &mut PgConnection,
    product_type_id: Uuid,
    version_id: Uuid,
) {
    sql_query("UPDATE product_types SET current_axis_config_version_id = $1 WHERE id = $2")
        .bind::<sql_types::Uuid, _>(version_id)
        .bind::<sql_types::Uuid, _>(product_type_id)
        .execute(conn)
        .expect("pointer update runs");
}

fn insert_legacy_product(conn: &mut PgConnection, product_type_id: Uuid) -> Uuid {
    let id = Uuid::new_v4();
    sql_query(
        "INSERT INTO products \
         (id, title_fa, title_en, slug, description, created_at, updated_at, \
          price_minor, currency, stock_quantity, product_type_id) \
         VALUES ($1, 'محصول آزمایشی', 'Legacy Product', $2, NULL, now(), now(), \
                 0, 'IRR', 0, $3)",
    )
    .bind::<sql_types::Uuid, _>(id)
    .bind::<sql_types::Text, _>(format!("mig-product-{id}"))
    .bind::<sql_types::Uuid, _>(product_type_id)
    .execute(conn)
    .expect("legacy product inserts");
    id
}

fn column_exists(conn: &mut PgConnection, table: &str, column: &str) -> bool {
    sql_query(
        "SELECT EXISTS (SELECT 1 FROM information_schema.columns \
         WHERE table_name = $1 AND column_name = $2) AS exists",
    )
    .bind::<sql_types::Text, _>(table.to_owned())
    .bind::<sql_types::Text, _>(column.to_owned())
    .get_result::<ExistsRow>(conn)
    .expect("column existence query runs")
    .exists
}

fn trigger_exists(conn: &mut PgConnection, trigger: &str) -> bool {
    sql_query(
        "SELECT EXISTS (SELECT 1 FROM information_schema.triggers \
         WHERE trigger_name = $1) AS exists",
    )
    .bind::<sql_types::Text, _>(trigger.to_owned())
    .get_result::<ExistsRow>(conn)
    .expect("trigger existence query runs")
    .exists
}

fn constraint_exists(conn: &mut PgConnection, constraint: &str) -> bool {
    sql_query("SELECT EXISTS (SELECT 1 FROM pg_constraint WHERE conname = $1) AS exists")
        .bind::<sql_types::Text, _>(constraint.to_owned())
        .get_result::<ExistsRow>(conn)
        .expect("constraint existence query runs")
        .exists
}

#[test]
fn migration_rejects_product_types_with_products_but_no_published_version() {
    let (name, mut conn) = scratch_database_without_phase_c();

    // Type A: has products, pointer is NULL (never published).
    let unpublished_type = insert_legacy_product_type(&mut conn);
    insert_legacy_product(&mut conn, unpublished_type);

    // Type B: has products, pointer names a draft version. The
    // Phase B pointer trigger rejects this on its own, so it is
    // disabled for the seeding only — the scenario simulates legacy
    // inconsistent data the Phase C validation must catch.
    let draft_type = insert_legacy_product_type(&mut conn);
    let draft_version = insert_axis_config_version(&mut conn, draft_type, 1, "draft");
    sql_query("ALTER TABLE product_types DISABLE TRIGGER trg_product_types_current_pointer_sealed")
        .execute(&mut conn)
        .expect("pointer sealed trigger disabled for seeding");
    set_current_axis_config_version(&mut conn, draft_type, draft_version);
    sql_query("ALTER TABLE product_types ENABLE TRIGGER trg_product_types_current_pointer_sealed")
        .execute(&mut conn)
        .expect("pointer sealed trigger re-enabled");
    insert_legacy_product(&mut conn, draft_type);

    let result = run_sql_file_in_transaction(&mut conn, &migration_file("up.sql"));
    let error = result.expect_err("migration with unresolvable legacy products must fail");
    let message = error.to_string();
    assert!(
        message.contains("lack a current sealed axis config version"),
        "diagnostic must name the failure, got: {message}"
    );
    assert!(
        message.contains(&unpublished_type.to_string()),
        "diagnostic must identify the type without a pointer, got: {message}"
    );
    assert!(
        message.contains(&draft_type.to_string()),
        "diagnostic must identify the type pointing at a draft, got: {message}"
    );

    // Atomic abort: no Phase C objects survive.
    assert!(
        !column_exists(&mut conn, "products", "axis_config_version_id"),
        "binding column must not exist after a rejected migration"
    );
    assert!(
        !constraint_exists(&mut conn, "fk_products_axis_config_version"),
        "composite FK must not exist after a rejected migration"
    );
    assert!(
        !trigger_exists(&mut conn, "trg_products_axis_config_version_sealed"),
        "sealed-ness trigger must not exist after a rejected migration"
    );

    drop_scratch_database(&name);
}

#[test]
fn migration_backfills_products_from_their_product_types_current_sealed_version() {
    let (name, mut conn) = scratch_database_without_phase_c();

    // Type with one sealed v1 (current) and one product.
    let sealed_type = insert_legacy_product_type(&mut conn);
    let v1 = insert_axis_config_version(&mut conn, sealed_type, 1, "sealed");
    set_current_axis_config_version(&mut conn, sealed_type, v1);
    let sealed_product = insert_legacy_product(&mut conn, sealed_type);

    // Type with a historical sealed v1, a newer sealed v2 that is
    // current, a draft v3, and one product.
    let evolving_type = insert_legacy_product_type(&mut conn);
    let _old_v1 = insert_axis_config_version(&mut conn, evolving_type, 1, "sealed");
    let current_v2 = insert_axis_config_version(&mut conn, evolving_type, 2, "sealed");
    let _draft_v3 = insert_axis_config_version(&mut conn, evolving_type, 3, "draft");
    set_current_axis_config_version(&mut conn, evolving_type, current_v2);
    let evolving_product = insert_legacy_product(&mut conn, evolving_type);

    // A type with no products at all needs no published version: it
    // must not abort the migration (only types with products are
    // validated).
    let _empty_type = insert_legacy_product_type(&mut conn);
    assert!(!column_exists(
        &mut conn,
        "products",
        "axis_config_version_id"
    ));

    run_sql_file_in_transaction(&mut conn, &migration_file("up.sql"))
        .expect("migration with valid legacy data applies");

    // The column is populated for every product, from its type's
    // current pointer.
    let backfilled = |conn: &mut PgConnection, product_id: Uuid| -> Uuid {
        sql_query("SELECT axis_config_version_id AS value FROM products WHERE id = $1")
            .bind::<sql_types::Uuid, _>(product_id)
            .get_result::<ScalarUuidRow>(conn)
            .expect("backfilled binding reads")
            .value
    };
    assert_eq!(backfilled(&mut conn, sealed_product), v1);
    assert_eq!(
        backfilled(&mut conn, evolving_product),
        current_v2,
        "the current version at migration time is the one that was published, not a historical v1 or a draft"
    );

    // The column is NOT NULL now.
    let is_nullable = sql_query(
        "SELECT is_nullable::TEXT AS value FROM information_schema.columns \
         WHERE table_name = 'products' AND column_name = 'axis_config_version_id'",
    )
    .get_result::<ScalarTextRow>(&mut conn)
    .expect("nullability reads")
    .value;
    assert_eq!(is_nullable, "NO");

    // Constraints and trigger exist.
    assert!(constraint_exists(
        &mut conn,
        "fk_products_axis_config_version"
    ));
    assert!(trigger_exists(
        &mut conn,
        "trg_products_axis_config_version_sealed"
    ));

    drop_scratch_database(&name);
}

#[test]
fn binding_is_enforced_by_the_database_after_the_migration() {
    let (name, mut conn) = scratch_database_without_phase_c();

    let owner_type = insert_legacy_product_type(&mut conn);
    let owner_v1 = insert_axis_config_version(&mut conn, owner_type, 1, "sealed");
    set_current_axis_config_version(&mut conn, owner_type, owner_v1);
    let product = insert_legacy_product(&mut conn, owner_type);

    run_sql_file_in_transaction(&mut conn, &migration_file("up.sql")).expect("migration applies");

    // Draft of the same type for the negative cases.
    let owner_draft = insert_axis_config_version(&mut conn, owner_type, 2, "draft");

    // Other type with its own sealed version.
    let other_type = insert_legacy_product_type(&mut conn);
    let other_v1 = insert_axis_config_version(&mut conn, other_type, 1, "sealed");
    set_current_axis_config_version(&mut conn, other_type, other_v1);

    // 1. Binding the product to another type's version fails the
    //    composite FK (immediate, so at the statement or at commit).
    sql_query("BEGIN").execute(&mut conn).expect("begin");
    let update = sql_query("UPDATE products SET axis_config_version_id = $1 WHERE id = $2")
        .bind::<sql_types::Uuid, _>(other_v1)
        .bind::<sql_types::Uuid, _>(product)
        .execute(&mut conn);
    let rejected = match update {
        Ok(_) => sql_query("COMMIT").execute(&mut conn).is_err(),
        Err(_) => {
            let _ = sql_query("ROLLBACK").execute(&mut conn);
            true
        }
    };
    assert!(rejected, "cross-type binding must fail the composite FK");

    // 2. Binding the product to a draft of its own type fails the
    //    deferred sealed-ness trigger at commit.
    sql_query("BEGIN").execute(&mut conn).expect("begin");
    sql_query("UPDATE products SET axis_config_version_id = $1 WHERE id = $2")
        .bind::<sql_types::Uuid, _>(owner_draft)
        .bind::<sql_types::Uuid, _>(product)
        .execute(&mut conn)
        .expect("update runs");
    assert!(
        sql_query("COMMIT").execute(&mut conn).is_err(),
        "draft binding must fail the sealed-ness trigger"
    );

    // 3. A version referenced by a product cannot be deleted. The
    //    immutability trigger blocks sealed deletes anyway; here the
    //    FK restriction is what the migration adds. Disable the
    //    immutability trigger (and the pointer FK is irrelevant: the
    //    owner's pointer names v1 too, so clear it first) to prove
    //    the products FK alone refuses the delete.
    sql_query(
        "ALTER TABLE product_type_axis_config_versions \
         DISABLE TRIGGER trg_product_type_axis_config_versions_immutable",
    )
    .execute(&mut conn)
    .expect("immutability trigger disabled");
    sql_query("UPDATE product_types SET current_axis_config_version_id = NULL WHERE id = $1")
        .bind::<sql_types::Uuid, _>(owner_type)
        .execute(&mut conn)
        .expect("owner pointer cleared");
    let delete = sql_query("DELETE FROM product_type_axis_config_versions WHERE id = $1")
        .bind::<sql_types::Uuid, _>(owner_v1)
        .execute(&mut conn);
    sql_query(
        "ALTER TABLE product_type_axis_config_versions \
         ENABLE TRIGGER trg_product_type_axis_config_versions_immutable",
    )
    .execute(&mut conn)
    .expect("immutability trigger re-enabled");
    assert!(
        delete.is_err(),
        "a version referenced by a product must be undeletable via FK"
    );

    // 4. The rejected updates left the original binding intact.
    let stored = sql_query("SELECT axis_config_version_id AS value FROM products WHERE id = $1")
        .bind::<sql_types::Uuid, _>(product)
        .get_result::<ScalarUuidRow>(&mut conn)
        .expect("binding reads")
        .value;
    assert_eq!(stored, owner_v1);

    drop_scratch_database(&name);
}

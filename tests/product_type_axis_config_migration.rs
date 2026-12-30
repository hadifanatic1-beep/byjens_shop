//! Migration-level proofs for the Phase B axis configuration
//! migration, run against throwaway scratch databases so the
//! shared test database (already migrated by CI) is untouched:
//!
//! * an invalid legacy `is_variant_axis` link (draft attribute,
//!   or a select attribute with no active option) aborts the
//!   migration with a diagnostic naming the offending
//!   product_type_id / attribute_id pairs, and leaves no
//!   partially created versions, axes, triggers, or pointer
//!   column behind (the validation runs before any DDL and the
//!   migration executes in one transaction, mirroring
//!   diesel_migrations);
//! * valid legacy data backfills sealed version 1 per product
//!   type — including types with zero axis links — copying only
//!   `is_variant_axis` links, in link order.

use std::{
    env,
    error::Error,
    path::{Path, PathBuf},
};

use diesel::{Connection, PgConnection, prelude::*, sql_query, sql_types};
use diesel_migrations::{MigrationHarness, embed_migrations};
use uuid::Uuid;

/// The configured test database URL (same source as
/// `tests/common/database.rs`; duplicated here so this binary
/// does not pull in unused common items).
fn test_database_url() -> Result<String, Box<dyn Error + Send + Sync>> {
    dotenvy::dotenv().ok();
    Ok(env::var("TEST_DATABASE_URL")?)
}

const MIGRATIONS: diesel_migrations::EmbeddedMigrations = embed_migrations!("migrations");

const PHASE_B_MIGRATION_DIR: &str = "2026-12-29-120000_create_product_type_axis_config_versions";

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
    format!("byjens_shop_mig_{}", Uuid::new_v4().simple())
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
/// dollar-quoted blocks (`$$...$$`, `$tag$...$tag$`), and
/// `--` line comments. Sufficient for this repository's
/// migration files; it mirrors what the migration runner
/// effectively executes per file inside one transaction.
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
        .join(PHASE_B_MIGRATION_DIR)
        .join(name);
    std::fs::read_to_string(&path).expect("migration file reads")
}

/// Applies every migration (including Phase B) to a scratch
/// database via the embedded migration harness, then reverts
/// the migrations that came after Phase B (Phase C binds
/// products to Phase B's tables, so it must be rolled back
/// first), then Phase B itself with its down.sql so legacy rows
/// can be seeded against the pre-Phase-B schema.
fn scratch_database_without_phase_b() -> (String, PgConnection) {
    let (name, mut conn) = create_scratch_database();

    conn.run_pending_migrations(MIGRATIONS)
        .expect("all migrations apply to the empty scratch database");

    // Revert every migration applied after Phase B, newest first.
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
                name > PHASE_B_MIGRATION_DIR
            })
            .collect();
    later_migrations.sort();
    later_migrations.reverse();

    for path in later_migrations {
        let down_sql = std::fs::read_to_string(path.join("down.sql")).expect("down.sql reads");
        run_sql_file_in_transaction(&mut conn, &down_sql)
            .expect("post-Phase-B migration reverts cleanly before Phase B");
    }

    run_sql_file_in_transaction(&mut conn, &migration_file("down.sql"))
        .expect("Phase B down migration reverts to the legacy schema");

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
         VALUES ($1, $2, 'نوع آزمایشی', 'Legacy Type', 'draft', now(), now())",
    )
    .bind::<sql_types::Uuid, _>(id)
    .bind::<sql_types::Text, _>(format!("mig-type-{id}"))
    .execute(conn)
    .expect("legacy product type inserts");
    id
}

fn insert_legacy_attribute(
    conn: &mut PgConnection,
    data_type: &str,
    status: &str,
    with_active_option: bool,
) -> Uuid {
    let id = Uuid::new_v4();
    sql_query(
        "INSERT INTO attributes (id, code, title_fa, title_en, data_type, status, created_at, updated_at) \
         VALUES ($1, $2, 'رنگ', 'Color', $3, $4, now(), now())",
    )
    .bind::<sql_types::Uuid, _>(id)
    .bind::<sql_types::Text, _>(format!("mig-attr-{id}"))
    .bind::<sql_types::Text, _>(data_type.to_owned())
    .bind::<sql_types::Text, _>(status.to_owned())
    .execute(conn)
    .expect("legacy attribute inserts");

    if with_active_option {
        sql_query(
            "INSERT INTO attribute_options (id, attribute_id, code, title_fa, title_en, sort_order, is_active) \
             VALUES ($1, $2, 'red', 'قرمز', 'Red', 1, true)",
        )
        .bind::<sql_types::Uuid, _>(Uuid::new_v4())
        .bind::<sql_types::Uuid, _>(id)
        .execute(conn)
        .expect("legacy option inserts");
    }

    id
}

fn insert_legacy_link(
    conn: &mut PgConnection,
    product_type_id: Uuid,
    attribute_id: Uuid,
    is_variant_axis: bool,
) {
    sql_query(
        "INSERT INTO product_type_attributes \
         (product_type_id, attribute_id, created_at, is_required, is_variant_axis) \
         VALUES ($1, $2, now(), false, $3)",
    )
    .bind::<sql_types::Uuid, _>(product_type_id)
    .bind::<sql_types::Uuid, _>(attribute_id)
    .bind::<sql_types::Bool, _>(is_variant_axis)
    .execute(conn)
    .expect("legacy link inserts");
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

#[test]
fn migration_rejects_invalid_legacy_axes_without_partial_backfill() {
    let (name, mut conn) = scratch_database_without_phase_b();

    // Two distinct violations on two draft product types:
    // (a) axis attribute still Draft, (b) active Select attribute
    // with no active option.
    let draft_type = insert_legacy_product_type(&mut conn);
    let draft_attribute = insert_legacy_attribute(&mut conn, "select", "draft", true);
    insert_legacy_link(&mut conn, draft_type, draft_attribute, true);

    let optionless_type = insert_legacy_product_type(&mut conn);
    let optionless_attribute = insert_legacy_attribute(&mut conn, "select", "active", false);
    insert_legacy_link(&mut conn, optionless_type, optionless_attribute, true);

    let result = run_sql_file_in_transaction(&mut conn, &migration_file("up.sql"));
    let error = result.expect_err("migration with invalid legacy axes must fail");
    let message = error.to_string();
    assert!(
        message.contains("invalid legacy axis links"),
        "diagnostic must name the failure, got: {message}"
    );
    assert!(
        message.contains(&draft_type.to_string()),
        "diagnostic must identify the draft-attribute product type, got: {message}"
    );
    assert!(
        message.contains(&optionless_type.to_string()),
        "diagnostic must identify the option-less product type, got: {message}"
    );

    // Atomic abort: no Phase B objects survive.
    assert!(
        !table_exists(&mut conn, "product_type_axis_config_versions"),
        "versions table must not exist after a rejected migration"
    );
    assert!(
        !table_exists(&mut conn, "product_type_axis_config_version_axes"),
        "axes table must not exist after a rejected migration"
    );
    assert!(
        !column_exists(&mut conn, "product_types", "current_axis_config_version_id"),
        "pointer column must not exist after a rejected migration"
    );

    drop_scratch_database(&name);
}

#[test]
fn migration_backfills_valid_legacy_axes_including_zero_axis_types() {
    let (name, mut conn) = scratch_database_without_phase_b();

    // Type with one valid axis link and one non-axis link (the
    // non-axis link must neither be validated nor copied).
    let axis_type = insert_legacy_product_type(&mut conn);
    let axis_attribute = insert_legacy_attribute(&mut conn, "select", "active", true);
    let plain_text_attribute = insert_legacy_attribute(&mut conn, "text", "draft", false);
    insert_legacy_link(&mut conn, axis_type, axis_attribute, true);
    insert_legacy_link(&mut conn, axis_type, plain_text_attribute, false);

    // Type with zero links at all.
    let empty_type = insert_legacy_product_type(&mut conn);

    run_sql_file_in_transaction(&mut conn, &migration_file("up.sql"))
        .expect("migration with valid legacy data applies");

    // Both types received a sealed version 1 and the pointer.
    for product_type_id in [axis_type, empty_type] {
        let status = sql_query(
            "SELECT versions.status AS value FROM product_type_axis_config_versions versions \
             WHERE versions.product_type_id = $1 AND versions.version_no = 1",
        )
        .bind::<sql_types::Uuid, _>(product_type_id)
        .get_result::<ScalarTextRow>(&mut conn)
        .expect("backfilled version reads");
        assert_eq!(status.value, "sealed");

        let pointer = sql_query(
            "SELECT product_types.current_axis_config_version_id AS value \
             FROM product_types WHERE product_types.id = $1",
        )
        .bind::<sql_types::Uuid, _>(product_type_id)
        .get_result::<ScalarUuidRow>(&mut conn)
        .expect("pointer reads");
        let version_id = sql_query(
            "SELECT versions.id AS value FROM product_type_axis_config_versions versions \
             WHERE versions.product_type_id = $1 AND versions.version_no = 1",
        )
        .bind::<sql_types::Uuid, _>(product_type_id)
        .get_result::<ScalarUuidRow>(&mut conn)
        .expect("version id reads");
        assert_eq!(pointer.value, version_id.value);
    }

    // Only the is_variant_axis link was copied, exactly once.
    let copied_axes = sql_query(
        "SELECT axes.attribute_id AS value FROM product_type_axis_config_version_axes axes \
         WHERE axes.product_type_id = $1 ORDER BY axes.sort_order ASC",
    )
    .bind::<sql_types::Uuid, _>(axis_type)
    .load::<ScalarUuidRow>(&mut conn)
    .expect("copied axes read");
    assert_eq!(
        copied_axes.iter().map(|row| row.value).collect::<Vec<_>>(),
        vec![axis_attribute]
    );

    // The zero-link type has a sealed version with no axes.
    let empty_axes = sql_query(
        "SELECT axes.attribute_id AS value FROM product_type_axis_config_version_axes axes \
         WHERE axes.product_type_id = $1",
    )
    .bind::<sql_types::Uuid, _>(empty_type)
    .load::<ScalarUuidRow>(&mut conn)
    .expect("empty type axes read");
    assert!(empty_axes.is_empty());

    drop_scratch_database(&name);
}

//! PostgreSQL constraint tests for the Phase E Inventory foundation.

use std::{env, error::Error};

use diesel::{Connection, PgConnection, prelude::*, sql_query, sql_types};
use diesel_migrations::{EmbeddedMigrations, MigrationHarness, embed_migrations};
use uuid::Uuid;

const MIGRATIONS: EmbeddedMigrations = embed_migrations!("migrations");

fn database_url() -> Result<String, Box<dyn Error + Send + Sync>> {
    dotenvy::dotenv().ok();
    Ok(env::var("TEST_DATABASE_URL")?)
}

fn database_url_with_name(base_url: &str, database: &str) -> String {
    match base_url.rsplit_once('/') {
        Some((prefix, _)) => format!("{prefix}/{database}"),
        None => base_url.to_owned(),
    }
}

struct ScratchDatabase {
    name: String,
    url: String,
}

impl ScratchDatabase {
    fn create() -> Self {
        let base = database_url().expect("TEST_DATABASE_URL is configured");
        let maintenance_url = database_url_with_name(&base, "postgres");
        let name = format!("byjens_shop_inventory_{}", Uuid::new_v4().simple());
        let mut maintenance =
            PgConnection::establish(&maintenance_url).expect("maintenance connection opens");
        sql_query(format!("CREATE DATABASE \"{name}\""))
            .execute(&mut maintenance)
            .expect("scratch database is created");

        let url = database_url_with_name(&base, &name);
        let mut connection = PgConnection::establish(&url).expect("scratch connection opens");
        connection
            .run_pending_migrations(MIGRATIONS)
            .expect("all migrations apply");

        Self { name, url }
    }

    fn connect(&self) -> PgConnection {
        PgConnection::establish(&self.url).expect("scratch connection opens")
    }
}

impl Drop for ScratchDatabase {
    fn drop(&mut self) {
        let Ok(base) = database_url() else { return };
        let maintenance_url = database_url_with_name(&base, "postgres");
        let Ok(mut maintenance) = PgConnection::establish(&maintenance_url) else {
            return;
        };
        let _ = sql_query(format!(
            "DROP DATABASE IF EXISTS \"{}\" WITH (FORCE)",
            self.name
        ))
        .execute(&mut maintenance);
    }
}

#[derive(QueryableByName)]
struct CountRow {
    #[diesel(sql_type = sql_types::BigInt)]
    count: i64,
}

fn count(conn: &mut PgConnection, sql: &str) -> i64 {
    sql_query(sql)
        .get_result::<CountRow>(conn)
        .expect("count query succeeds")
        .count
}

#[test]
fn sellable_identity_has_one_inventory_item_with_stock_per_warehouse() {
    let db = ScratchDatabase::create();
    let mut conn = db.connect();
    let item_id = Uuid::new_v4();
    let sellable_id = Uuid::new_v4();
    let warehouse_a = Uuid::new_v4();
    let warehouse_b = Uuid::new_v4();

    sql_query("INSERT INTO warehouses (id, code, name, status, created_at, updated_at) VALUES ($1, 'NORTH', 'North', 'active', now(), now()), ($2, 'SOUTH', 'South', 'active', now(), now())")
        .bind::<sql_types::Uuid, _>(warehouse_a)
        .bind::<sql_types::Uuid, _>(warehouse_b)
        .execute(&mut conn)
        .expect("warehouses insert");

    // No FK to Product's sellable_items table is intentional: this is an
    // opaque integration reference, not cross-feature database ownership.
    sql_query(
        "INSERT INTO inventory_items (id, sellable_item_id, created_at) VALUES ($1, $2, now())",
    )
    .bind::<sql_types::Uuid, _>(item_id)
    .bind::<sql_types::Uuid, _>(sellable_id)
    .execute(&mut conn)
    .expect("inventory item insert");

    conn.transaction::<(), diesel::result::Error, _>(|conn| {
        sql_query("INSERT INTO inventory_stock_levels (inventory_item_id, warehouse_id, on_hand_quantity, reserved_quantity, updated_at) VALUES ($1, $2, 0, 0, now()), ($1, $3, 0, 0, now())")
            .bind::<sql_types::Uuid, _>(item_id)
            .bind::<sql_types::Uuid, _>(warehouse_a)
            .bind::<sql_types::Uuid, _>(warehouse_b)
            .execute(conn)?;

        // Every non-zero balance must be explained by an immutable ledger entry.
        sql_query(
            "INSERT INTO inventory_stock_movements
             (id, inventory_item_id, warehouse_id, sequence, movement_type, quantity_delta,
              quantity_before, quantity_after, reason_code, idempotency_key, recorded_at)
             VALUES
             ($1, $2, $3, 1, 'opening_balance', 5, 0, 5, 'opening_balance', $4, now()),
             ($5, $2, $6, 1, 'opening_balance', 7, 0, 7, 'opening_balance', $7, now())",
        )
        .bind::<sql_types::Uuid, _>(Uuid::new_v4())
        .bind::<sql_types::Uuid, _>(item_id)
        .bind::<sql_types::Uuid, _>(warehouse_a)
        .bind::<sql_types::Uuid, _>(Uuid::new_v4())
        .bind::<sql_types::Uuid, _>(Uuid::new_v4())
        .bind::<sql_types::Uuid, _>(warehouse_b)
        .bind::<sql_types::Uuid, _>(Uuid::new_v4())
        .execute(conn)?;

        sql_query(
            "UPDATE inventory_stock_levels
             SET on_hand_quantity = 5, reserved_quantity = 1, last_movement_sequence = 1
             WHERE inventory_item_id = $1 AND warehouse_id = $2",
        )
        .bind::<sql_types::Uuid, _>(item_id)
        .bind::<sql_types::Uuid, _>(warehouse_a)
        .execute(conn)?;

        sql_query(
            "UPDATE inventory_stock_levels
             SET on_hand_quantity = 7, reserved_quantity = 2, last_movement_sequence = 1
             WHERE inventory_item_id = $1 AND warehouse_id = $2",
        )
        .bind::<sql_types::Uuid, _>(item_id)
        .bind::<sql_types::Uuid, _>(warehouse_b)
        .execute(conn)?;

        Ok(())
    })
    .expect("stock exists independently in both warehouses with ledger history");

    assert_eq!(
        count(
            &mut conn,
            "SELECT count(*) AS count FROM inventory_stock_levels"
        ),
        2
    );

    let duplicate = sql_query(
        "INSERT INTO inventory_items (id, sellable_item_id, created_at) VALUES ($1, $2, now())",
    )
    .bind::<sql_types::Uuid, _>(Uuid::new_v4())
    .bind::<sql_types::Uuid, _>(sellable_id)
    .execute(&mut conn);
    assert!(
        duplicate.is_err(),
        "one sellable identity has at most one inventory item"
    );
}

#[test]
fn stock_level_rejects_negative_and_over_reserved_quantities() {
    let db = ScratchDatabase::create();
    let mut conn = db.connect();
    let item_id = Uuid::new_v4();
    let warehouse_id = Uuid::new_v4();

    sql_query("INSERT INTO warehouses (id, code, name, status, created_at, updated_at) VALUES ($1, 'MAIN', 'Main', 'active', now(), now())")
        .bind::<sql_types::Uuid, _>(warehouse_id)
        .execute(&mut conn)
        .expect("warehouse insert");
    sql_query(
        "INSERT INTO inventory_items (id, sellable_item_id, created_at) VALUES ($1, $2, now())",
    )
    .bind::<sql_types::Uuid, _>(item_id)
    .bind::<sql_types::Uuid, _>(Uuid::new_v4())
    .execute(&mut conn)
    .expect("inventory item insert");

    let negative = sql_query("INSERT INTO inventory_stock_levels (inventory_item_id, warehouse_id, on_hand_quantity, reserved_quantity, updated_at) VALUES ($1, $2, -1, 0, now())")
        .bind::<sql_types::Uuid, _>(item_id)
        .bind::<sql_types::Uuid, _>(warehouse_id)
        .execute(&mut conn);
    assert!(negative.is_err());

    let over_reserved = sql_query("INSERT INTO inventory_stock_levels (inventory_item_id, warehouse_id, on_hand_quantity, reserved_quantity, updated_at) VALUES ($1, $2, 2, 3, now())")
        .bind::<sql_types::Uuid, _>(item_id)
        .bind::<sql_types::Uuid, _>(warehouse_id)
        .execute(&mut conn);
    assert!(over_reserved.is_err());
}

#[test]
fn phase_e5_adds_monotonic_inventory_lifecycle_and_durable_outbox_inbox() {
    let db = ScratchDatabase::create();
    let mut conn = db.connect();
    let reference = Uuid::new_v4();
    let inventory_item_id = Uuid::new_v4();
    let event_id = Uuid::new_v4();

    sql_query(
        "INSERT INTO inventory_items (id, sellable_item_id, created_at) VALUES ($1, $2, now())",
    )
    .bind::<sql_types::Uuid, _>(inventory_item_id)
    .bind::<sql_types::Uuid, _>(reference)
    .execute(&mut conn)
    .expect("legacy-compatible inventory item insert");

    assert_eq!(
        count(
            &mut conn,
            "SELECT count(*) AS count FROM inventory_items WHERE status = 'active' AND lifecycle_revision = 1"
        ),
        1
    );

    sql_query(
        "UPDATE inventory_items SET status = 'retired', lifecycle_revision = 2 WHERE id = $1",
    )
    .bind::<sql_types::Uuid, _>(inventory_item_id)
    .execute(&mut conn)
    .expect("retirement transition persists");

    assert_eq!(
        count(
            &mut conn,
            "SELECT count(*) AS count FROM inventory_items WHERE status = 'retired' AND lifecycle_revision = 2"
        ),
        1
    );
    let reactivation = sql_query(
        "UPDATE inventory_items SET status = 'active', lifecycle_revision = 1 WHERE id = $1",
    )
    .bind::<sql_types::Uuid, _>(inventory_item_id)
    .execute(&mut conn);
    assert!(
        reactivation.is_err(),
        "retired inventory identities cannot reactivate"
    );

    sql_query(
        "INSERT INTO inventory_lifecycle_inbox (event_id, subject_id, subject_revision, event_type) VALUES ($1, $2, 2, 'sellable_item.retired') ON CONFLICT DO NOTHING",
    )
    .bind::<sql_types::Uuid, _>(event_id)
    .bind::<sql_types::Uuid, _>(reference)
    .execute(&mut conn)
    .expect("first inbox delivery");
    sql_query(
        "INSERT INTO inventory_lifecycle_inbox (event_id, subject_id, subject_revision, event_type) VALUES ($1, $2, 2, 'sellable_item.retired') ON CONFLICT DO NOTHING",
    )
    .bind::<sql_types::Uuid, _>(event_id)
    .bind::<sql_types::Uuid, _>(reference)
    .execute(&mut conn)
    .expect("duplicate inbox delivery is ignored");
    assert_eq!(
        count(
            &mut conn,
            "SELECT count(*) AS count FROM inventory_lifecycle_inbox WHERE event_id = (SELECT event_id FROM inventory_lifecycle_inbox LIMIT 1)"
        ),
        1
    );

    let outbox_id = Uuid::new_v4();
    // subject_id intentionally has no FK: the retirement fact survives
    // Product's cascading deletion of the source sellable identity.
    sql_query(
        "INSERT INTO product_sellable_item_outbox
         (id, subject_id, subject_revision, event_type, schema_version, payload, occurred_at, available_at)
         VALUES ($1, $2, 2, 'sellable_item.retired', 1, '{}'::jsonb, now(), now())",
    )
    .bind::<sql_types::Uuid, _>(outbox_id)
    .bind::<sql_types::Uuid, _>(Uuid::new_v4())
    .execute(&mut conn)
    .expect("outbox event without source row");

    assert_eq!(
        count(
            &mut conn,
            "SELECT count(*) AS count FROM product_sellable_item_outbox WHERE id = (SELECT id FROM product_sellable_item_outbox LIMIT 1)"
        ),
        1
    );
    let payload_mutation = sql_query(
        "UPDATE product_sellable_item_outbox SET payload = '{\"tampered\":true}'::jsonb WHERE id = $1",
    )
    .bind::<sql_types::Uuid, _>(outbox_id)
    .execute(&mut conn);
    assert!(
        payload_mutation.is_err(),
        "outbox event facts are immutable"
    );
}

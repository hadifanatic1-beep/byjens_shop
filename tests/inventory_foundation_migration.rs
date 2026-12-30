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

    sql_query("INSERT INTO inventory_stock_levels (inventory_item_id, warehouse_id, on_hand_quantity, reserved_quantity, updated_at) VALUES ($1, $2, 5, 1, now()), ($1, $3, 7, 2, now())")
        .bind::<sql_types::Uuid, _>(item_id)
        .bind::<sql_types::Uuid, _>(warehouse_a)
        .bind::<sql_types::Uuid, _>(warehouse_b)
        .execute(&mut conn)
        .expect("stock exists independently in both warehouses");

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

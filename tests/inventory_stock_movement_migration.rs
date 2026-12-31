//! PostgreSQL tests for the E6 stock movement ledger constraints.

use std::{env, error::Error};

use diesel::{
    Connection, PgConnection, prelude::*, result::Error as DieselError, sql_query, sql_types,
};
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
        let name = format!("byjens_shop_stock_movement_{}", Uuid::new_v4().simple());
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

#[derive(QueryableByName)]
struct StockSequenceRow {
    #[diesel(sql_type = sql_types::BigInt)]
    last_movement_sequence: i64,
    #[diesel(sql_type = sql_types::BigInt)]
    on_hand_quantity: i64,
}

fn count(conn: &mut PgConnection, sql: &str) -> i64 {
    sql_query(sql)
        .get_result::<CountRow>(conn)
        .expect("count query succeeds")
        .count
}

fn create_zero_stock(conn: &mut PgConnection) -> (Uuid, Uuid) {
    let item_id = Uuid::new_v4();
    let warehouse_id = Uuid::new_v4();

    sql_query("INSERT INTO warehouses (id, code, name, status, created_at, updated_at) VALUES ($1, 'MAIN', 'Main', 'active', now(), now())")
        .bind::<sql_types::Uuid, _>(warehouse_id)
        .execute(conn)
        .expect("warehouse insert");
    sql_query(
        "INSERT INTO inventory_items (id, sellable_item_id, created_at) VALUES ($1, $2, now())",
    )
    .bind::<sql_types::Uuid, _>(item_id)
    .bind::<sql_types::Uuid, _>(Uuid::new_v4())
    .execute(conn)
    .expect("inventory item insert");
    sql_query(
        "INSERT INTO inventory_stock_levels (inventory_item_id, warehouse_id, on_hand_quantity, reserved_quantity, updated_at) VALUES ($1, $2, 0, 0, now())",
    )
    .bind::<sql_types::Uuid, _>(item_id)
    .bind::<sql_types::Uuid, _>(warehouse_id)
    .execute(conn)
    .expect("zero stock level insert");

    (item_id, warehouse_id)
}

fn insert_receipt(
    conn: &mut PgConnection,
    item_id: Uuid,
    warehouse_id: Uuid,
    movement_id: Uuid,
    idempotency_key: Uuid,
) -> Result<usize, DieselError> {
    sql_query(
        "INSERT INTO inventory_stock_movements
         (id, inventory_item_id, warehouse_id, sequence, movement_type, quantity_delta,
          quantity_before, quantity_after, reason_code, idempotency_key, recorded_at)
         VALUES ($1, $2, $3, 1, 'receipt', 5, 0, 5, NULL, $4, now())",
    )
    .bind::<sql_types::Uuid, _>(movement_id)
    .bind::<sql_types::Uuid, _>(item_id)
    .bind::<sql_types::Uuid, _>(warehouse_id)
    .bind::<sql_types::Uuid, _>(idempotency_key)
    .execute(conn)
}

#[test]
fn ledger_and_stock_projection_commit_atomically_and_history_is_immutable() {
    let db = ScratchDatabase::create();
    let mut conn = db.connect();
    let (item_id, warehouse_id) = create_zero_stock(&mut conn);

    conn.transaction::<(), DieselError, _>(|conn| {
        insert_receipt(conn, item_id, warehouse_id, Uuid::new_v4(), Uuid::new_v4())?;
        sql_query(
            "UPDATE inventory_stock_levels
             SET on_hand_quantity = 5, last_movement_sequence = 1, updated_at = now()
             WHERE inventory_item_id = $1 AND warehouse_id = $2",
        )
        .bind::<sql_types::Uuid, _>(item_id)
        .bind::<sql_types::Uuid, _>(warehouse_id)
        .execute(conn)?;
        Ok(())
    })
    .expect("movement and projection commit together");

    assert_eq!(
        count(
            &mut conn,
            "SELECT count(*) AS count FROM inventory_stock_movements"
        ),
        1
    );
    let level = sql_query(
        "SELECT last_movement_sequence, on_hand_quantity
         FROM inventory_stock_levels WHERE inventory_item_id = $1 AND warehouse_id = $2",
    )
    .bind::<sql_types::Uuid, _>(item_id)
    .bind::<sql_types::Uuid, _>(warehouse_id)
    .get_result::<StockSequenceRow>(&mut conn)
    .expect("stock projection loads");
    assert_eq!(level.last_movement_sequence, 1);
    assert_eq!(level.on_hand_quantity, 5);

    let movement_update = sql_query(
        "UPDATE inventory_stock_movements SET quantity_delta = 6 WHERE inventory_item_id = $1",
    )
    .bind::<sql_types::Uuid, _>(item_id)
    .execute(&mut conn);
    assert!(movement_update.is_err(), "movement updates are rejected");

    let movement_delete =
        sql_query("DELETE FROM inventory_stock_movements WHERE inventory_item_id = $1")
            .bind::<sql_types::Uuid, _>(item_id)
            .execute(&mut conn);
    assert!(movement_delete.is_err(), "movement deletes are rejected");
}

#[test]
fn movement_without_matching_stock_projection_cannot_commit() {
    let db = ScratchDatabase::create();
    let mut conn = db.connect();
    let (item_id, warehouse_id) = create_zero_stock(&mut conn);

    let result = conn.transaction::<(), DieselError, _>(|conn| {
        insert_receipt(conn, item_id, warehouse_id, Uuid::new_v4(), Uuid::new_v4())?;
        Ok(())
    });
    assert!(
        result.is_err(),
        "ledger-only transaction must fail at commit"
    );
    assert_eq!(
        count(
            &mut conn,
            "SELECT count(*) AS count FROM inventory_stock_movements"
        ),
        0
    );
}

#[test]
fn stock_projection_without_matching_movement_cannot_commit() {
    let db = ScratchDatabase::create();
    let mut conn = db.connect();
    let (item_id, warehouse_id) = create_zero_stock(&mut conn);

    let result = conn.transaction::<(), DieselError, _>(|conn| {
        sql_query(
            "UPDATE inventory_stock_levels
             SET on_hand_quantity = 5, last_movement_sequence = 1, updated_at = now()
             WHERE inventory_item_id = $1 AND warehouse_id = $2",
        )
        .bind::<sql_types::Uuid, _>(item_id)
        .bind::<sql_types::Uuid, _>(warehouse_id)
        .execute(conn)?;
        Ok(())
    });
    assert!(
        result.is_err(),
        "projection-only transaction must fail at commit"
    );
    let level = sql_query(
        "SELECT last_movement_sequence, on_hand_quantity
         FROM inventory_stock_levels WHERE inventory_item_id = $1 AND warehouse_id = $2",
    )
    .bind::<sql_types::Uuid, _>(item_id)
    .bind::<sql_types::Uuid, _>(warehouse_id)
    .get_result::<StockSequenceRow>(&mut conn)
    .expect("stock projection remains unchanged after rollback");
    assert_eq!(level.last_movement_sequence, 0);
    assert_eq!(level.on_hand_quantity, 0);
}

#[test]
fn idempotency_key_and_stock_pair_sequence_are_unique() {
    let db = ScratchDatabase::create();
    let mut conn = db.connect();
    let (item_id, warehouse_id) = create_zero_stock(&mut conn);
    let movement_id = Uuid::new_v4();
    let idempotency_key = Uuid::new_v4();

    conn.transaction::<(), DieselError, _>(|conn| {
        insert_receipt(conn, item_id, warehouse_id, movement_id, idempotency_key)?;
        sql_query(
            "UPDATE inventory_stock_levels
             SET on_hand_quantity = 5, last_movement_sequence = 1, updated_at = now()
             WHERE inventory_item_id = $1 AND warehouse_id = $2",
        )
        .bind::<sql_types::Uuid, _>(item_id)
        .bind::<sql_types::Uuid, _>(warehouse_id)
        .execute(conn)?;
        Ok(())
    })
    .expect("first movement commits");

    let duplicate_key = sql_query(
        "INSERT INTO inventory_stock_movements
         (id, inventory_item_id, warehouse_id, sequence, movement_type, quantity_delta,
          quantity_before, quantity_after, idempotency_key, recorded_at)
         VALUES ($1, $2, $3, 2, 'receipt', 1, 5, 6, $4, now())",
    )
    .bind::<sql_types::Uuid, _>(Uuid::new_v4())
    .bind::<sql_types::Uuid, _>(item_id)
    .bind::<sql_types::Uuid, _>(warehouse_id)
    .bind::<sql_types::Uuid, _>(idempotency_key)
    .execute(&mut conn);
    assert!(duplicate_key.is_err(), "idempotency key is globally unique");

    let duplicate_sequence = sql_query(
        "INSERT INTO inventory_stock_movements
         (id, inventory_item_id, warehouse_id, sequence, movement_type, quantity_delta,
          quantity_before, quantity_after, idempotency_key, recorded_at)
         VALUES ($1, $2, $3, 1, 'receipt', 1, 0, 1, $4, now())",
    )
    .bind::<sql_types::Uuid, _>(Uuid::new_v4())
    .bind::<sql_types::Uuid, _>(item_id)
    .bind::<sql_types::Uuid, _>(warehouse_id)
    .bind::<sql_types::Uuid, _>(Uuid::new_v4())
    .execute(&mut conn);
    assert!(
        duplicate_sequence.is_err(),
        "movement sequence is unique per stock pair"
    );
}

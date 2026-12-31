//! PostgreSQL constraints for Order persistence, using a disposable database.

use std::{env, error::Error};

use diesel::{Connection, PgConnection, connection::SimpleConnection, prelude::*, sql_query, sql_types};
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
        let name = format!("byjens_shop_order_{}", Uuid::new_v4().simple());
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

fn count(conn: &mut PgConnection, sql: &str, order_id: Uuid) -> i64 {
    sql_query(sql)
        .bind::<sql_types::Uuid, _>(order_id)
        .get_result::<CountRow>(conn)
        .expect("count query succeeds")
        .count
}

#[test]
fn order_snapshots_are_persisted_and_order_items_cascade_with_the_order() {
    let db = ScratchDatabase::create();
    let mut conn = db.connect();
    let order_id = Uuid::new_v4();
    let user_id = Uuid::new_v4();
    let product_id = Uuid::new_v4();
    let item_id = Uuid::new_v4();

    // The user ID is an opaque Authentication/User reference. Buyer and
    // recipient details intentionally differ for gift/shipping scenarios.
    sql_query(
        "INSERT INTO orders (
            id, number, buyer_user_id, status,
            buyer_first_name, buyer_last_name, buyer_phone, buyer_email,
            recipient_name, recipient_phone, shipping_country, shipping_region,
            shipping_city, shipping_postal_code, shipping_address_line_1,
            shipping_address_line_2, shipping_latitude_e7, shipping_longitude_e7,
            currency, subtotal_minor, total_minor, total_quantity,
            reservation_expires_at, created_at, updated_at
        ) VALUES (
            $1, 'ORD-TEST-0001', $2, 'pending_payment',
            'Ada', 'Lovelace', '+12025550100', 'ada@example.com',
            'Grace Hopper', '+12025550101', 'US', 'Virginia',
            'Ashburn', '20147', '123 Main Street',
            NULL, 390438000, -774874000,
            'USD', 2500, 2500, 2, NULL, now(), now()
        )",
    )
    .bind::<sql_types::Uuid, _>(order_id)
    .bind::<sql_types::Uuid, _>(user_id)
    .execute(&mut conn)
    .expect("order snapshot insert succeeds");

    sql_query(
        "INSERT INTO order_items (
            id, order_id, product_id, variant_id, sku_snapshot, title_snapshot,
            quantity, fulfilled_quantity, unit_price_minor, line_total_minor
        ) VALUES ($1, $2, $3, NULL, 'SKU-1', 'Widget snapshot', 2, 0, 1250, 2500)",
    )
    .bind::<sql_types::Uuid, _>(item_id)
    .bind::<sql_types::Uuid, _>(order_id)
    .bind::<sql_types::Uuid, _>(product_id)
    .execute(&mut conn)
    .expect("order item insert succeeds");

    assert_eq!(
        count(
            &mut conn,
            "SELECT count(*) AS count FROM order_items WHERE order_id = $1",
            order_id
        ),
        1
    );

    sql_query("DELETE FROM orders WHERE id = $1")
        .bind::<sql_types::Uuid, _>(order_id)
        .execute(&mut conn)
        .expect("order deletes");

    assert_eq!(
        count(
            &mut conn,
            "SELECT count(*) AS count FROM order_items WHERE order_id = $1",
            order_id
        ),
        0,
        "order item rows are owned by and cascade with their order"
    );
}

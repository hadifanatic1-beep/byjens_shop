use std::{env, error::Error};

use diesel::{prelude::*, sql_types::Text};
use diesel_async::RunQueryDsl;

use byjens_shop::shared::database::{DbPool, create_pool};

const EXPECTED_TEST_DATABASE: &str = "byjens_shop_test";

#[derive(QueryableByName)]
struct DatabaseNameRow {
    #[diesel(sql_type = Text)]
    name: String,
}

/// The configured integration-test database URL. Tests that build
/// their own pools (rather than using [`setup`]) must still run
/// against the same guarded test database: call [`setup`] (or
/// otherwise verify `current_database()`) before proceeding.
pub fn test_database_url() -> Result<String, Box<dyn Error + Send + Sync>> {
    dotenvy::dotenv().ok();

    Ok(env::var("TEST_DATABASE_URL")?)
}

pub async fn setup() -> Result<DbPool, Box<dyn Error + Send + Sync>> {
    let database_url = test_database_url()?;

    let pool =
        create_pool(&database_url).map_err(|error| std::io::Error::other(error.to_string()))?;

    let mut connection = pool
        .get()
        .await
        .map_err(|error| std::io::Error::other(error.to_string()))?;

    let database = diesel::sql_query("SELECT current_database() AS name")
        .get_result::<DatabaseNameRow>(&mut connection)
        .await?;

    if database.name != EXPECTED_TEST_DATABASE {
        return Err(format!(
            "Integration tests must run against {}, but connected to: {}",
            EXPECTED_TEST_DATABASE, database.name
        )
        .into());
    }

    drop(connection);

    Ok(pool)
}

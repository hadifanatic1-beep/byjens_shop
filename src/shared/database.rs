use diesel_async::{
    AsyncPgConnection,
    pooled_connection::{AsyncDieselConnectionManager, deadpool::Pool},
};

pub type DbPool = Pool<AsyncPgConnection>;

pub const DEFAULT_POOL_MAX_SIZE: usize = 10;

pub fn create_pool(database_url: &str) -> Result<DbPool, String> {
    create_pool_with_max_size(database_url, DEFAULT_POOL_MAX_SIZE)
}

pub fn create_pool_with_max_size(database_url: &str, max_size: usize) -> Result<DbPool, String> {
    let config = AsyncDieselConnectionManager::<AsyncPgConnection>::new(database_url);

    Pool::builder(config)
        .max_size(max_size.max(1))
        .build()
        .map_err(|error| error.to_string())
}

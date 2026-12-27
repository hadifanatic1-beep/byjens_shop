use diesel::result::{DatabaseErrorKind, Error as DieselError};

use crate::features::product::application::ports::ProductRepositoryError;

pub fn map_diesel_error(error: DieselError) -> ProductRepositoryError {
    match error {
        DieselError::DatabaseError(DatabaseErrorKind::UniqueViolation, info) => {
            match info.constraint_name() {
                Some("uq_products_slug") => ProductRepositoryError::DuplicateSlug,
                _ => {
                    tracing::error!("Unexpected unique constraint violation");
                    ProductRepositoryError::Storage("Unexpected unique constraint violation".into())
                }
            }
        }

        DieselError::DatabaseError(DatabaseErrorKind::ForeignKeyViolation, info) => {
            match info.constraint_name() {
                Some("fk_product_categories_category") => ProductRepositoryError::CategoryNotFound,
                Some("fk_products_product_type") => ProductRepositoryError::ProductTypeNotFound,
                _ => {
                    tracing::error!(
                        constraint = ?info.constraint_name(),
                        "Foreign key constraint violation"
                    );

                    ProductRepositoryError::Storage("Foreign key constraint violation".into())
                }
            }
        }

        DieselError::NotFound => ProductRepositoryError::NotFound,

        other => {
            tracing::error!("Database operation failed: {other}");
            ProductRepositoryError::Storage(Box::new(other))
        }
    }
}

pub fn map_pool_error(
    error: diesel_async::pooled_connection::deadpool::PoolError,
) -> ProductRepositoryError {
    tracing::error!("Failed to get database connection: {error}");
    ProductRepositoryError::Storage(Box::new(error))
}

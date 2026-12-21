use diesel::result::{DatabaseErrorKind, Error as DieselError};

use crate::features::category::{
    application::ports::CategoryRepositoryError,
    infrastructure::persistence::transaction_error::CategoryTransactionError,
};

pub fn map_diesel_error(error: DieselError) -> CategoryRepositoryError {
    match error {
        DieselError::DatabaseError(DatabaseErrorKind::UniqueViolation, info) => {
            match info.constraint_name() {
                Some("categories_slug_unique") => CategoryRepositoryError::Duplicate,
                _ => {
                    tracing::error!("Unexpected unique constraint violation");
                    CategoryRepositoryError::Storage(
                        "Unexpected unique constraint violation".into(),
                    )
                }
            }
        }

        DieselError::NotFound => CategoryRepositoryError::NotFound,

        other => {
            tracing::error!("Database operation failed: {other}");
            CategoryRepositoryError::Storage(Box::new(other))
        }
    }
}

pub fn map_delete_error(error: DieselError) -> CategoryRepositoryError {
    match error {
        DieselError::DatabaseError(DatabaseErrorKind::ForeignKeyViolation, info)
            if info.constraint_name() == Some("categories_parent_id_fkey") =>
        {
            CategoryRepositoryError::HasChildren
        }

        other => map_diesel_error(other),
    }
}

pub fn map_pool_error(
    error: diesel_async::pooled_connection::deadpool::PoolError,
) -> CategoryRepositoryError {
    tracing::error!("Failed to get database connection: {error}");
    CategoryRepositoryError::Storage(Box::new(error))
}

pub fn map_transaction_error(error: CategoryTransactionError) -> CategoryRepositoryError {
    match error {
        CategoryTransactionError::Repository(error) => error,
        CategoryTransactionError::Database(error) => map_diesel_error(error),
    }
}

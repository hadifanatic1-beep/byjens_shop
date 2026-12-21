use diesel::result::Error as DieselError;
use thiserror::Error;

use crate::features::category::application::ports::CategoryRepositoryError;

#[derive(Debug, Error)]
pub enum CategoryTransactionError {
    #[error(transparent)]
    Repository(#[from] CategoryRepositoryError),

    #[error(transparent)]
    Database(#[from] DieselError),
}

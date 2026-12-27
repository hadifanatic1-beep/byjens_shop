use async_trait::async_trait;
use diesel::prelude::*;
use diesel_async::{AsyncConnection, RunQueryDsl};

use crate::{
    features::category::{
        application::ports::{
            CategoryFilterEntry, CategoryFilterRepository, CategoryFilterRepositoryError,
        },
        domain::CategoryId,
    },
    schema::category_attribute_filters,
    shared::{database::DbPool, kernel::AttributeId},
};

pub struct PostgresCategoryFilterRepository {
    pool: DbPool,
}

impl PostgresCategoryFilterRepository {
    pub fn new(pool: DbPool) -> Self {
        Self { pool }
    }
}

fn map_diesel_error(error: diesel::result::Error) -> CategoryFilterRepositoryError {
    CategoryFilterRepositoryError::Storage(error.to_string())
}

#[async_trait]
impl CategoryFilterRepository for PostgresCategoryFilterRepository {
    async fn list_filters(
        &self,
        category_id: CategoryId,
    ) -> Result<Vec<CategoryFilterEntry>, CategoryFilterRepositoryError> {
        let mut conn = self
            .pool
            .get()
            .await
            .map_err(|error| CategoryFilterRepositoryError::Storage(error.to_string()))?;

        let rows = category_attribute_filters::table
            .filter(category_attribute_filters::category_id.eq(category_id.value()))
            .order((
                category_attribute_filters::sort_order.asc(),
                category_attribute_filters::attribute_id.asc(),
            ))
            .select((
                category_attribute_filters::attribute_id,
                category_attribute_filters::sort_order,
            ))
            .load::<(uuid::Uuid, i32)>(&mut conn)
            .await
            .map_err(map_diesel_error)?;

        Ok(rows
            .into_iter()
            .map(|(attribute_id, sort_order)| CategoryFilterEntry {
                attribute_id: AttributeId::from_uuid(attribute_id),
                sort_order,
            })
            .collect())
    }

    async fn replace_filters(
        &self,
        category_id: CategoryId,
        filters: Vec<CategoryFilterEntry>,
    ) -> Result<(), CategoryFilterRepositoryError> {
        let mut conn = self
            .pool
            .get()
            .await
            .map_err(|error| CategoryFilterRepositoryError::Storage(error.to_string()))?;

        conn.transaction::<(), TransactionError, _>(async |conn| {
            diesel::delete(
                category_attribute_filters::table
                    .filter(category_attribute_filters::category_id.eq(category_id.value())),
            )
            .execute(conn)
            .await?;

            if !filters.is_empty() {
                let values: Vec<_> = filters
                    .iter()
                    .map(|entry| {
                        (
                            category_attribute_filters::category_id.eq(category_id.value()),
                            category_attribute_filters::attribute_id.eq(entry.attribute_id.value()),
                            category_attribute_filters::sort_order.eq(entry.sort_order),
                        )
                    })
                    .collect();

                diesel::insert_into(category_attribute_filters::table)
                    .values(values)
                    .execute(conn)
                    .await?;
            }

            Ok(())
        })
        .await
        .map_err(map_transaction_error)
    }

    async fn remove_filter(
        &self,
        category_id: CategoryId,
        attribute_id: AttributeId,
    ) -> Result<(), CategoryFilterRepositoryError> {
        let mut conn = self
            .pool
            .get()
            .await
            .map_err(|error| CategoryFilterRepositoryError::Storage(error.to_string()))?;

        let affected = diesel::delete(
            category_attribute_filters::table
                .filter(category_attribute_filters::category_id.eq(category_id.value()))
                .filter(category_attribute_filters::attribute_id.eq(attribute_id.value())),
        )
        .execute(&mut conn)
        .await
        .map_err(map_diesel_error)?;

        if affected == 0 {
            return Err(CategoryFilterRepositoryError::NotFound);
        }

        Ok(())
    }
}

#[derive(Debug, thiserror::Error)]
enum TransactionError {
    #[error(transparent)]
    Diesel(#[from] diesel::result::Error),

    #[error(transparent)]
    Repository(#[from] CategoryFilterRepositoryError),
}

fn map_transaction_error(error: TransactionError) -> CategoryFilterRepositoryError {
    match error {
        TransactionError::Repository(error) => error,
        TransactionError::Diesel(error) => map_diesel_error(error),
    }
}

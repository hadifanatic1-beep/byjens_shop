use std::collections::HashMap;

use async_trait::async_trait;
use chrono::{DateTime, Duration, Utc};
use diesel::{prelude::*, sql_query};
use diesel_async::{AsyncConnection, RunQueryDsl};
use uuid::Uuid;

use crate::{
    features::attribute::{
        application::ports::{AttributeRepository, AttributeRepositoryError},
        domain::{
            attribute::Attribute,
            error::AttributeError,
            value_objects::{AttributeCode, AttributeId, AttributeOptionId},
        },
        infrastructure::persistence::{
            mapping::{
                attribute_data_type::attribute_data_type_to_db,
                attribute_status::attribute_status_to_db,
                database_error_mapper::{map_diesel_error, map_pool_error},
                map_attribute_row,
            },
            models::{AttributeOptionRow, AttributeRow, NewAttributeOptionRow, NewAttributeRow},
        },
    },
    schema::{attribute_options, attributes},
    shared::database::DbPool,
};

pub struct PostgresAttributeRepository {
    pool: DbPool,
}

impl PostgresAttributeRepository {
    pub fn new(pool: DbPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl AttributeRepository for PostgresAttributeRepository {
    async fn insert(&self, attribute: Attribute) -> Result<(), AttributeRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_pool_error)?;

        let result = conn
            .transaction::<_, TransactionError, _>(async |conn| {
                let attribute_row = NewAttributeRow {
                    id: attribute.id().value(),
                    code: attribute.code().as_str().to_owned(),
                    title_fa: attribute.title_fa().as_str().to_owned(),
                    title_en: attribute.title_en().as_str().to_owned(),
                    description: attribute.description().map(str::to_owned),
                    data_type: attribute_data_type_to_db(attribute.data_type()).to_owned(),
                    unit: attribute.unit().map(|unit| unit.as_str().to_owned()),
                    status: attribute_status_to_db(attribute.status()).to_owned(),
                    created_at: attribute.created_at(),
                    updated_at: attribute.updated_at(),
                };

                diesel::insert_into(attributes::table)
                    .values(&attribute_row)
                    .execute(conn)
                    .await?;

                let option_rows: Vec<NewAttributeOptionRow> = attribute
                    .options()
                    .iter()
                    .map(|option| NewAttributeOptionRow {
                        id: option.id().value(),
                        attribute_id: attribute.id().value(),
                        code: option.code().as_str().to_owned(),
                        title_fa: option.title_fa().as_str().to_owned(),
                        title_en: option.title_en().as_str().to_owned(),
                        sort_order: option.sort_order(),
                        is_active: option.is_active(),
                    })
                    .collect();

                if !option_rows.is_empty() {
                    diesel::insert_into(attribute_options::table)
                        .values(&option_rows)
                        .execute(conn)
                        .await?;
                }

                Ok(())
            })
            .await;

        result.map_err(map_transaction_error)
    }

    async fn update(
        &self,
        attribute: Attribute,
        expected_updated_at: DateTime<Utc>,
    ) -> Result<Attribute, AttributeRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_pool_error)?;

        let result = conn
            .transaction::<_, TransactionError, _>(async |conn| {
                let attribute_id = attribute.id().value();

                let existing = attributes::table
                    .find(attribute_id)
                    .for_update()
                    .select(AttributeRow::as_select())
                    .first::<AttributeRow>(conn)
                    .await
                    .optional()?;

                let Some(existing) = existing else {
                    return Err(AttributeRepositoryError::NotFound.into());
                };

                if existing.updated_at != expected_updated_at {
                    return Err(AttributeRepositoryError::Conflict.into());
                }

                // PostgreSQL timestamps have microsecond precision. Advance the
                // persisted token by at least one microsecond so two successful
                // writes can never share the same optimistic-lock version.
                let updated_at = std::cmp::max(
                    attribute.updated_at(),
                    existing.updated_at + Duration::microseconds(1),
                );

                diesel::update(attributes::table.find(attribute_id))
                    .set((
                        attributes::title_fa.eq(attribute.title_fa().as_str().to_owned()),
                        attributes::title_en.eq(attribute.title_en().as_str().to_owned()),
                        attributes::description.eq(attribute.description().map(str::to_owned)),
                        attributes::unit.eq(attribute.unit().map(|unit| unit.as_str().to_owned())),
                        attributes::status
                            .eq(attribute_status_to_db(attribute.status()).to_owned()),
                        attributes::updated_at.eq(updated_at),
                    ))
                    .execute(conn)
                    .await?;

                let existing_option_ids: Vec<Uuid> = attribute_options::table
                    .filter(attribute_options::attribute_id.eq(attribute_id))
                    .select(attribute_options::id)
                    .load::<Uuid>(conn)
                    .await?;

                if !(attribute.options().is_empty() && existing_option_ids.is_empty()) {
                    sql_query("SET CONSTRAINTS uq_attribute_options_sort_order DEFERRED")
                        .execute(conn)
                        .await?;

                    let mut new_options = Vec::new();

                    for option in attribute.options() {
                        if existing_option_ids.contains(&option.id().value()) {
                            diesel::update(
                                attribute_options::table
                                    .filter(attribute_options::attribute_id.eq(attribute_id))
                                    .filter(attribute_options::id.eq(option.id().value())),
                            )
                            .set((
                                attribute_options::title_fa
                                    .eq(option.title_fa().as_str().to_owned()),
                                attribute_options::title_en
                                    .eq(option.title_en().as_str().to_owned()),
                                attribute_options::sort_order.eq(option.sort_order()),
                                attribute_options::is_active.eq(option.is_active()),
                            ))
                            .execute(conn)
                            .await?;
                        } else {
                            new_options.push(NewAttributeOptionRow {
                                id: option.id().value(),
                                attribute_id,
                                code: option.code().as_str().to_owned(),
                                title_fa: option.title_fa().as_str().to_owned(),
                                title_en: option.title_en().as_str().to_owned(),
                                sort_order: option.sort_order(),
                                is_active: option.is_active(),
                            });
                        }
                    }

                    if !new_options.is_empty() {
                        diesel::insert_into(attribute_options::table)
                            .values(&new_options)
                            .execute(conn)
                            .await?;
                    }
                }

                let attribute_row = attributes::table
                    .find(attribute_id)
                    .select(AttributeRow::as_select())
                    .first::<AttributeRow>(conn)
                    .await?;

                let option_rows = attribute_options::table
                    .filter(attribute_options::attribute_id.eq(attribute_id))
                    .order(attribute_options::sort_order.asc())
                    .select(AttributeOptionRow::as_select())
                    .load::<AttributeOptionRow>(conn)
                    .await?;

                Ok(map_attribute_row(attribute_row, option_rows)?)
            })
            .await;

        result.map_err(map_transaction_error)
    }

    async fn find_by_id(
        &self,
        id: AttributeId,
    ) -> Result<Option<Attribute>, AttributeRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_pool_error)?;

        let result = conn
            .build_transaction()
            .repeatable_read()
            .read_only()
            .run::<_, TransactionError, _>(async |conn| {
                let attribute_row = attributes::table
                    .find(id.value())
                    .select(AttributeRow::as_select())
                    .first::<AttributeRow>(conn)
                    .await
                    .optional()?;

                let Some(attribute_row) = attribute_row else {
                    return Ok(None);
                };

                let option_rows = attribute_options::table
                    .filter(attribute_options::attribute_id.eq(id.value()))
                    .order(attribute_options::sort_order.asc())
                    .select(AttributeOptionRow::as_select())
                    .load::<AttributeOptionRow>(conn)
                    .await?;

                let attribute = map_attribute_row(attribute_row, option_rows)?;

                Ok(Some(attribute))
            })
            .await;

        result.map_err(map_transaction_error)
    }

    async fn find_by_code(
        &self,
        code: &AttributeCode,
    ) -> Result<Option<Attribute>, AttributeRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_pool_error)?;

        let result = conn
            .build_transaction()
            .repeatable_read()
            .read_only()
            .run::<_, TransactionError, _>(async |conn| {
                let attribute_row = attributes::table
                    .filter(attributes::code.eq(code.as_str()))
                    .select(AttributeRow::as_select())
                    .first::<AttributeRow>(conn)
                    .await
                    .optional()?;

                let Some(attribute_row) = attribute_row else {
                    return Ok(None);
                };

                let option_rows = attribute_options::table
                    .filter(attribute_options::attribute_id.eq(attribute_row.id))
                    .order(attribute_options::sort_order.asc())
                    .select(AttributeOptionRow::as_select())
                    .load::<AttributeOptionRow>(conn)
                    .await?;

                let attribute = map_attribute_row(attribute_row, option_rows)?;

                Ok(Some(attribute))
            })
            .await;

        result.map_err(map_transaction_error)
    }

    async fn reorder_options(
        &self,
        attribute_id: AttributeId,
        option_id: AttributeOptionId,
        new_position: i32,
        now: DateTime<Utc>,
    ) -> Result<(), AttributeRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_pool_error)?;

        let result = conn
            .transaction::<_, TransactionError, _>(async |conn| {
                let attribute_row = attributes::table
                    .find(attribute_id.value())
                    .for_update()
                    .select(AttributeRow::as_select())
                    .first::<AttributeRow>(conn)
                    .await
                    .optional()?
                    .ok_or(AttributeRepositoryError::NotFound)?;

                let option_rows = attribute_options::table
                    .filter(attribute_options::attribute_id.eq(attribute_id.value()))
                    .order(attribute_options::sort_order.asc())
                    .select(AttributeOptionRow::as_select())
                    .load::<AttributeOptionRow>(conn)
                    .await?;

                let mut attribute = map_attribute_row(attribute_row, option_rows)?;
                let updated_at =
                    std::cmp::max(now, attribute.updated_at() + Duration::microseconds(1));

                let mut original_positions = HashMap::with_capacity(attribute.options().len());

                for option in attribute.options() {
                    original_positions.insert(option.id().value(), option.sort_order());
                }

                attribute.reorder_options(option_id, new_position, now)?;

                let mut changed_positions = Vec::new();

                for option in attribute.options() {
                    let old_position =
                        original_positions
                            .get(&option.id().value())
                            .ok_or_else(|| {
                                AttributeRepositoryError::InvalidStoredData(
                                    "Option missing from original positions".to_owned(),
                                )
                            })?;

                    if *old_position != option.sort_order() {
                        changed_positions.push((option.id().value(), option.sort_order()));
                    }
                }

                if changed_positions.is_empty() {
                    return Ok(());
                }

                sql_query("SET CONSTRAINTS uq_attribute_options_sort_order DEFERRED")
                    .execute(conn)
                    .await?;

                for (id, new_sort_order) in changed_positions {
                    let affected_rows = diesel::update(
                        attribute_options::table
                            .filter(attribute_options::attribute_id.eq(attribute_id.value()))
                            .filter(attribute_options::id.eq(id)),
                    )
                    .set(attribute_options::sort_order.eq(new_sort_order))
                    .execute(conn)
                    .await?;

                    if affected_rows != 1 {
                        return Err(AttributeRepositoryError::InvalidStoredData(
                            "Expected exactly one attribute option to be updated".to_owned(),
                        )
                        .into());
                    }
                }

                diesel::update(attributes::table.find(attribute_id.value()))
                    .set(attributes::updated_at.eq(updated_at))
                    .execute(conn)
                    .await?;

                Ok(())
            })
            .await;

        result.map_err(map_transaction_error)
    }
}

#[derive(Debug, thiserror::Error)]
enum TransactionError {
    #[error(transparent)]
    Diesel(#[from] diesel::result::Error),

    #[error(transparent)]
    Repository(#[from] AttributeRepositoryError),
}

impl From<AttributeError> for TransactionError {
    fn from(error: AttributeError) -> Self {
        Self::Repository(error.into())
    }
}

fn map_transaction_error(error: TransactionError) -> AttributeRepositoryError {
    match error {
        TransactionError::Diesel(error) => map_diesel_error(error),
        TransactionError::Repository(error) => error,
    }
}

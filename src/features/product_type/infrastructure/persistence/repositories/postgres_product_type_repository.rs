use async_trait::async_trait;
use chrono::{DateTime, Duration, Utc};
use diesel::prelude::*;
use diesel_async::{AsyncConnection, RunQueryDsl};
use uuid::Uuid;

use crate::{
    features::product_type::{
        application::{
            ports::{ProductTypeRepository, ProductTypeRepositoryError},
            read_models::ProductTypeAttributeLink,
        },
        domain::{ProductType, ProductTypeCode, ProductTypeError, ProductTypeId},
        infrastructure::persistence::{
            mapping::{
                database_error_mapper::{map_diesel_error, map_pool_error},
                map_product_type_row, product_type_status_to_db,
            },
            models::{NewProductTypeRow, ProductTypeRow},
        },
    },
    schema::{product_type_attributes, product_types},
    shared::{database::DbPool, kernel::AttributeId},
};

pub struct PostgresProductTypeRepository {
    pool: DbPool,
}

impl PostgresProductTypeRepository {
    pub fn new(pool: DbPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl ProductTypeRepository for PostgresProductTypeRepository {
    async fn insert(&self, product_type: ProductType) -> Result<(), ProductTypeRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_pool_error)?;

        let result = conn
            .transaction::<_, TransactionError, _>(async |conn| {
                let row = NewProductTypeRow {
                    id: product_type.id().value(),
                    code: product_type.code().as_str().to_owned(),
                    title_fa: product_type.title_fa().as_str().to_owned(),
                    title_en: product_type.title_en().as_str().to_owned(),
                    description: product_type.description().map(str::to_owned),
                    status: product_type_status_to_db(product_type.status()).to_owned(),
                    created_at: product_type.created_at(),
                    updated_at: product_type.updated_at(),
                };

                diesel::insert_into(product_types::table)
                    .values(&row)
                    .execute(conn)
                    .await?;

                Ok(())
            })
            .await;

        result.map_err(map_transaction_error)
    }

    async fn update(
        &self,
        product_type: ProductType,
        expected_updated_at: DateTime<Utc>,
    ) -> Result<ProductType, ProductTypeRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_pool_error)?;

        let result = conn
            .transaction::<_, TransactionError, _>(async |conn| {
                let product_type_id = product_type.id().value();

                let existing = product_types::table
                    .find(product_type_id)
                    .for_update()
                    .select(ProductTypeRow::as_select())
                    .first::<ProductTypeRow>(conn)
                    .await
                    .optional()?;

                let Some(existing) = existing else {
                    return Err(ProductTypeRepositoryError::NotFound.into());
                };

                if existing.updated_at != expected_updated_at {
                    return Err(ProductTypeRepositoryError::Conflict.into());
                }

                // PostgreSQL timestamps have microsecond precision. Advance the
                // persisted token by at least one microsecond so two successful
                // writes can never share the same optimistic-lock version.
                let updated_at = std::cmp::max(
                    product_type.updated_at(),
                    existing.updated_at + Duration::microseconds(1),
                );

                diesel::update(product_types::table.find(product_type_id))
                    .set((
                        product_types::title_fa.eq(product_type.title_fa().as_str().to_owned()),
                        product_types::title_en.eq(product_type.title_en().as_str().to_owned()),
                        product_types::description
                            .eq(product_type.description().map(str::to_owned)),
                        product_types::status
                            .eq(product_type_status_to_db(product_type.status()).to_owned()),
                        product_types::updated_at.eq(updated_at),
                    ))
                    .execute(conn)
                    .await?;

                let row = product_types::table
                    .find(product_type_id)
                    .select(ProductTypeRow::as_select())
                    .first::<ProductTypeRow>(conn)
                    .await?;

                Ok(map_product_type_row(row)?)
            })
            .await;

        result.map_err(map_transaction_error)
    }

    async fn find_by_id(
        &self,
        id: ProductTypeId,
    ) -> Result<Option<ProductType>, ProductTypeRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_pool_error)?;

        let result = conn
            .build_transaction()
            .repeatable_read()
            .read_only()
            .run::<_, TransactionError, _>(async |conn| {
                let row = product_types::table
                    .find(id.value())
                    .select(ProductTypeRow::as_select())
                    .first::<ProductTypeRow>(conn)
                    .await
                    .optional()?;

                let Some(row) = row else {
                    return Ok(None);
                };

                Ok(Some(map_product_type_row(row)?))
            })
            .await;

        result.map_err(map_transaction_error)
    }

    async fn find_by_code(
        &self,
        code: &ProductTypeCode,
    ) -> Result<Option<ProductType>, ProductTypeRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_pool_error)?;

        let result = conn
            .build_transaction()
            .repeatable_read()
            .read_only()
            .run::<_, TransactionError, _>(async |conn| {
                let row = product_types::table
                    .filter(product_types::code.eq(code.as_str()))
                    .select(ProductTypeRow::as_select())
                    .first::<ProductTypeRow>(conn)
                    .await
                    .optional()?;

                let Some(row) = row else {
                    return Ok(None);
                };

                Ok(Some(map_product_type_row(row)?))
            })
            .await;

        result.map_err(map_transaction_error)
    }

    async fn attach_attribute(
        &self,
        product_type_id: ProductTypeId,
        attribute_id: AttributeId,
        is_required: bool,
        is_variant_axis: bool,
    ) -> Result<(), ProductTypeRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_pool_error)?;

        diesel::insert_into(product_type_attributes::table)
            .values((
                product_type_attributes::product_type_id.eq(product_type_id.value()),
                product_type_attributes::attribute_id.eq(attribute_id.value()),
                product_type_attributes::created_at.eq(Utc::now()),
                product_type_attributes::is_required.eq(is_required),
                product_type_attributes::is_variant_axis.eq(is_variant_axis),
            ))
            .execute(&mut conn)
            .await
            .map_err(map_diesel_error)?;

        Ok(())
    }

    async fn detach_attribute(
        &self,
        product_type_id: ProductTypeId,
        attribute_id: AttributeId,
    ) -> Result<(), ProductTypeRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_pool_error)?;

        let affected = diesel::delete(
            product_type_attributes::table
                .filter(product_type_attributes::product_type_id.eq(product_type_id.value()))
                .filter(product_type_attributes::attribute_id.eq(attribute_id.value())),
        )
        .execute(&mut conn)
        .await
        .map_err(map_diesel_error)?;

        if affected == 0 {
            return Err(ProductTypeRepositoryError::AttributeLinkNotFound);
        }

        Ok(())
    }

    async fn list_attribute_links(
        &self,
        product_type_id: ProductTypeId,
    ) -> Result<Vec<ProductTypeAttributeLink>, ProductTypeRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_pool_error)?;

        let rows = product_type_attributes::table
            .filter(product_type_attributes::product_type_id.eq(product_type_id.value()))
            .order((
                product_type_attributes::created_at.asc(),
                product_type_attributes::attribute_id.asc(),
            ))
            .select((
                product_type_attributes::attribute_id,
                product_type_attributes::is_required,
                product_type_attributes::is_variant_axis,
            ))
            .load::<(Uuid, bool, bool)>(&mut conn)
            .await
            .map_err(map_diesel_error)?;

        Ok(rows
            .into_iter()
            .map(
                |(attribute_id, is_required, is_variant_axis)| ProductTypeAttributeLink {
                    attribute_id: AttributeId::from_uuid(attribute_id),
                    is_required,
                    is_variant_axis,
                },
            )
            .collect())
    }
}

#[derive(Debug, thiserror::Error)]
enum TransactionError {
    #[error(transparent)]
    Diesel(#[from] diesel::result::Error),

    #[error(transparent)]
    Repository(#[from] ProductTypeRepositoryError),
}

impl From<ProductTypeError> for TransactionError {
    fn from(error: ProductTypeError) -> Self {
        Self::Repository(error.into())
    }
}

fn map_transaction_error(error: TransactionError) -> ProductTypeRepositoryError {
    match error {
        TransactionError::Diesel(error) => map_diesel_error(error),
        TransactionError::Repository(error) => error,
    }
}

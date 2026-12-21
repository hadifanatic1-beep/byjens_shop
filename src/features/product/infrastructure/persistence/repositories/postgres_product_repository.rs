use async_trait::async_trait;
use chrono::Utc;
use diesel::prelude::*;
use diesel_async::RunQueryDsl;

use crate::{
    features::product::{
        application::ports::{ProductRepository, ProductRepositoryError},
        domain::{Product, ProductId, ProductSlug},
        infrastructure::persistence::{
            mapping::{map_diesel_error, map_pool_error, map_product_row, map_product_rows},
            models::{NewProductRow, ProductRow},
        },
    },
    schema::products,
    shared::{
        database::DbPool,
        pagination::{PaginatedResult, Pagination},
    },
};

pub struct PostgresProductRepository {
    pool: DbPool,
}

impl PostgresProductRepository {
    pub fn new(pool: DbPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl ProductRepository for PostgresProductRepository {
    async fn insert(&self, product: Product) -> Result<(), ProductRepositoryError> {
        let mut connection = self.pool.get().await.map_err(map_pool_error)?;

        diesel::insert_into(products::table)
            .values(NewProductRow::from(&product))
            .execute(&mut connection)
            .await
            .map_err(map_diesel_error)?;

        Ok(())
    }

    async fn find_by_id(&self, id: ProductId) -> Result<Option<Product>, ProductRepositoryError> {
        let mut connection = self.pool.get().await.map_err(map_pool_error)?;

        let row = products::table
            .find(id.value())
            .select(ProductRow::as_select())
            .first::<ProductRow>(&mut connection)
            .await
            .optional()
            .map_err(map_diesel_error)?;

        row.map(map_product_row).transpose()
    }

    async fn find_by_slug(
        &self,
        slug: &ProductSlug,
    ) -> Result<Option<Product>, ProductRepositoryError> {
        let mut connection = self.pool.get().await.map_err(map_pool_error)?;

        let row = products::table
            .filter(products::slug.eq(slug.as_str()))
            .select(ProductRow::as_select())
            .first::<ProductRow>(&mut connection)
            .await
            .optional()
            .map_err(map_diesel_error)?;

        row.map(map_product_row).transpose()
    }

    async fn update(&self, product: Product) -> Result<Product, ProductRepositoryError> {
        let mut connection = self.pool.get().await.map_err(map_pool_error)?;

        let updated = diesel::update(products::table.find(product.id().value()))
            .set((
                products::title_fa.eq(product.title_fa().as_str()),
                products::title_en.eq(product.title_en().as_str()),
                products::slug.eq(product.slug().as_str()),
                products::description.eq(product.description()),
                products::updated_at.eq(Utc::now()),
            ))
            .returning(ProductRow::as_returning())
            .get_result::<ProductRow>(&mut connection)
            .await
            .map_err(map_diesel_error)?;

        map_product_row(updated)
    }

    async fn delete(&self, id: ProductId) -> Result<(), ProductRepositoryError> {
        let mut connection = self.pool.get().await.map_err(map_pool_error)?;

        let affected = diesel::delete(products::table.find(id.value()))
            .execute(&mut connection)
            .await
            .map_err(map_diesel_error)?;

        if affected == 0 {
            return Err(ProductRepositoryError::NotFound);
        }

        Ok(())
    }

    async fn list(
        &self,
        pagination: Pagination,
    ) -> Result<PaginatedResult<Product>, ProductRepositoryError> {
        let mut connection = self.pool.get().await.map_err(map_pool_error)?;

        let total = products::table
            .count()
            .get_result::<i64>(&mut connection)
            .await
            .map_err(map_diesel_error)?;

        let rows = products::table
            .order((products::created_at.desc(), products::id.desc()))
            .limit(i64::from(pagination.per_page()))
            .offset(pagination.offset() as i64)
            .select(ProductRow::as_select())
            .load::<ProductRow>(&mut connection)
            .await
            .map_err(map_diesel_error)?;

        let items = map_product_rows(rows)?;

        Ok(PaginatedResult {
            items,
            total: total as u64,
            page: pagination.page(),
            per_page: pagination.per_page(),
        })
    }
}

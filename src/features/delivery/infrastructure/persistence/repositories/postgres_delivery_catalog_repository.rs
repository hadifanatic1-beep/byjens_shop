use std::collections::HashMap;

use async_trait::async_trait;
use diesel::prelude::*;
use diesel_async::{AsyncConnection, RunQueryDsl};

use crate::{
    features::delivery::{
        application::{
            ports::{DeliveryCatalogRepository, DeliveryCatalogRepositoryError},
            read_models::DeliveryMethodWithCoverage,
        },
        domain::{DeliveryCoverageRule, DeliveryMethod},
        infrastructure::persistence::{
            mapping::{
                map_catalog_diesel_error, map_catalog_pool_error, map_coverage_rule_row,
                map_method_row,
            },
            models::{
                DeliveryCoverageRuleRow, DeliveryMethodRow, NewDeliveryCoverageRuleRow,
                NewDeliveryMethodRow,
            },
        },
    },
    schema::{delivery_coverage_rules, delivery_methods},
    shared::database::DbPool,
};

pub struct PostgresDeliveryCatalogRepository {
    pool: DbPool,
}

impl PostgresDeliveryCatalogRepository {
    pub fn new(pool: DbPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl DeliveryCatalogRepository for PostgresDeliveryCatalogRepository {
    async fn insert_method(
        &self,
        method: DeliveryMethod,
    ) -> Result<(), DeliveryCatalogRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_catalog_pool_error)?;
        let row = NewDeliveryMethodRow::from(&method);
        diesel::insert_into(delivery_methods::table)
            .values(&row)
            .execute(&mut conn)
            .await
            .map_err(map_catalog_diesel_error)?;
        Ok(())
    }

    async fn insert_coverage_rule(
        &self,
        rule: DeliveryCoverageRule,
    ) -> Result<(), DeliveryCatalogRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_catalog_pool_error)?;
        let row = NewDeliveryCoverageRuleRow::from(&rule);
        diesel::insert_into(delivery_coverage_rules::table)
            .values(&row)
            .execute(&mut conn)
            .await
            .map_err(map_catalog_diesel_error)?;
        Ok(())
    }

    async fn list_active_methods_with_coverage(
        &self,
    ) -> Result<Vec<DeliveryMethodWithCoverage>, DeliveryCatalogRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_catalog_pool_error)?;
        conn.build_transaction()
            .repeatable_read()
            .read_only()
            .run::<_, TransactionError, _>(async |conn| {
                let method_rows = delivery_methods::table
                    .filter(delivery_methods::is_active.eq(true))
                    .order(delivery_methods::code.asc())
                    .select(DeliveryMethodRow::as_select())
                    .load::<DeliveryMethodRow>(conn)
                    .await?;

                if method_rows.is_empty() {
                    return Ok(Vec::new());
                }

                let method_ids = method_rows.iter().map(|row| row.id).collect::<Vec<_>>();
                let rule_rows = delivery_coverage_rules::table
                    .filter(delivery_coverage_rules::delivery_method_id.eq_any(&method_ids))
                    .filter(delivery_coverage_rules::is_active.eq(true))
                    .order((
                        delivery_coverage_rules::delivery_method_id.asc(),
                        delivery_coverage_rules::priority.desc(),
                        delivery_coverage_rules::id.asc(),
                    ))
                    .select(DeliveryCoverageRuleRow::as_select())
                    .load::<DeliveryCoverageRuleRow>(conn)
                    .await?;

                let mut rules_by_method = HashMap::new();
                for row in rule_rows {
                    let rule = map_coverage_rule_row(row)?;
                    rules_by_method
                        .entry(rule.delivery_method_id())
                        .or_insert_with(Vec::new)
                        .push(rule);
                }

                method_rows
                    .into_iter()
                    .map(|row| {
                        let method = map_method_row(row)?;
                        let rules = rules_by_method.remove(&method.id()).unwrap_or_default();
                        Ok(DeliveryMethodWithCoverage { method, rules })
                    })
                    .collect()
            })
            .await
            .map_err(map_transaction_error)
    }
}

#[derive(Debug, thiserror::Error)]
enum TransactionError {
    #[error(transparent)]
    Repository(#[from] DeliveryCatalogRepositoryError),
    #[error(transparent)]
    Database(#[from] diesel::result::Error),
}

fn map_transaction_error(error: TransactionError) -> DeliveryCatalogRepositoryError {
    match error {
        TransactionError::Repository(error) => error,
        TransactionError::Database(error) => map_catalog_diesel_error(error),
    }
}

use async_trait::async_trait;
use thiserror::Error;

use crate::features::delivery::{
    application::read_models::DeliveryMethodWithCoverage,
    domain::{
        DeliveryCoverageRule, DeliveryCoverageRuleError, DeliveryMethod, DeliveryMethodError,
    },
};

#[derive(Debug, Error)]
pub enum DeliveryCatalogRepositoryError {
    #[error("Delivery method code already exists")]
    DuplicateMethodCode,
    #[error("An equivalent coverage rule already exists for this method")]
    DuplicateCoverageRule,
    #[error("Delivery method was not found")]
    MethodNotFound,
    #[error("Invalid delivery catalog data stored in database: {0}")]
    InvalidStoredData(String),
    #[error(transparent)]
    MethodDomain(#[from] DeliveryMethodError),
    #[error(transparent)]
    CoverageDomain(#[from] DeliveryCoverageRuleError),
    #[error("Delivery catalog storage operation failed")]
    Storage(#[source] Box<dyn std::error::Error + Send + Sync>),
}

#[cfg_attr(test, mockall::automock)]
#[async_trait]
pub trait DeliveryCatalogRepository: Send + Sync {
    async fn insert_method(
        &self,
        method: DeliveryMethod,
    ) -> Result<(), DeliveryCatalogRepositoryError>;

    async fn insert_coverage_rule(
        &self,
        rule: DeliveryCoverageRule,
    ) -> Result<(), DeliveryCatalogRepositoryError>;

    async fn list_active_methods_with_coverage(
        &self,
    ) -> Result<Vec<DeliveryMethodWithCoverage>, DeliveryCatalogRepositoryError>;
}

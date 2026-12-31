use std::sync::Arc;

use chrono::{DateTime, Utc};

use crate::features::delivery::{
    application::{
        ports::{DeliveryCatalogRepository, DeliveryCatalogRepositoryError},
        read_models::DeliveryMethodWithCoverage,
    },
    domain::{
        DeliveryAddress, DeliveryCoverageRule, DeliveryCoverageRuleError, DeliveryMethod,
        DeliveryMethodError, DeliveryQuote,
    },
};

#[derive(Debug, Clone)]
pub struct CreateDeliveryMethodCommand {
    pub code: String,
    pub title: String,
    pub fee_minor: i64,
    pub currency: String,
    pub min_delivery_days: i32,
    pub max_delivery_days: i32,
    pub is_active: bool,
    pub now: DateTime<Utc>,
}

#[derive(Debug, thiserror::Error)]
pub enum CreateDeliveryMethodError {
    #[error(transparent)]
    Domain(#[from] DeliveryMethodError),
    #[error("Delivery method code already exists")]
    DuplicateCode,
    #[error("Unexpected error while creating delivery method")]
    Unexpected(#[source] DeliveryCatalogRepositoryError),
}

pub struct CreateDeliveryMethod {
    repository: Arc<dyn DeliveryCatalogRepository>,
}

impl CreateDeliveryMethod {
    pub fn new(repository: Arc<dyn DeliveryCatalogRepository>) -> Self {
        Self { repository }
    }

    pub async fn execute(
        &self,
        command: CreateDeliveryMethodCommand,
    ) -> Result<DeliveryMethod, CreateDeliveryMethodError> {
        let method = DeliveryMethod::new(
            command.code,
            command.title,
            command.fee_minor,
            command.currency,
            command.min_delivery_days,
            command.max_delivery_days,
            command.is_active,
            command.now,
        )?;
        self.repository
            .insert_method(method.clone())
            .await
            .map_err(|error| match error {
                DeliveryCatalogRepositoryError::MethodDomain(error) => {
                    CreateDeliveryMethodError::Domain(error)
                }
                DeliveryCatalogRepositoryError::DuplicateMethodCode => {
                    CreateDeliveryMethodError::DuplicateCode
                }
                other => CreateDeliveryMethodError::Unexpected(other),
            })?;
        Ok(method)
    }
}

#[derive(Debug, Clone)]
pub struct CreateDeliveryCoverageRuleCommand {
    pub delivery_method_id: uuid::Uuid,
    pub country_code: String,
    pub region: Option<String>,
    pub city: Option<String>,
    pub postal_code_prefix: Option<String>,
    pub priority: i32,
    pub is_active: bool,
    pub now: DateTime<Utc>,
}

#[derive(Debug, thiserror::Error)]
pub enum CreateDeliveryCoverageRuleError {
    #[error(transparent)]
    Domain(#[from] DeliveryCoverageRuleError),
    #[error("Delivery method was not found")]
    MethodNotFound,
    #[error("An equivalent coverage rule already exists for this method")]
    DuplicateRule,
    #[error("Unexpected error while creating delivery coverage rule")]
    Unexpected(#[source] DeliveryCatalogRepositoryError),
}

pub struct CreateDeliveryCoverageRule {
    repository: Arc<dyn DeliveryCatalogRepository>,
}

impl CreateDeliveryCoverageRule {
    pub fn new(repository: Arc<dyn DeliveryCatalogRepository>) -> Self {
        Self { repository }
    }

    pub async fn execute(
        &self,
        command: CreateDeliveryCoverageRuleCommand,
    ) -> Result<DeliveryCoverageRule, CreateDeliveryCoverageRuleError> {
        let rule = DeliveryCoverageRule::new(
            command.delivery_method_id,
            command.country_code,
            command.region,
            command.city,
            command.postal_code_prefix,
            command.priority,
            command.is_active,
            command.now,
        )?;
        self.repository
            .insert_coverage_rule(rule.clone())
            .await
            .map_err(|error| match error {
                DeliveryCatalogRepositoryError::CoverageDomain(error) => {
                    CreateDeliveryCoverageRuleError::Domain(error)
                }
                DeliveryCatalogRepositoryError::MethodNotFound => {
                    CreateDeliveryCoverageRuleError::MethodNotFound
                }
                DeliveryCatalogRepositoryError::DuplicateCoverageRule => {
                    CreateDeliveryCoverageRuleError::DuplicateRule
                }
                other => CreateDeliveryCoverageRuleError::Unexpected(other),
            })?;
        Ok(rule)
    }
}

#[derive(Debug, thiserror::Error)]
#[error("Unexpected error while calculating delivery quotes")]
pub struct GetDeliveryQuotesError(#[source] pub DeliveryCatalogRepositoryError);

pub struct GetDeliveryQuotes {
    repository: Arc<dyn DeliveryCatalogRepository>,
}

impl GetDeliveryQuotes {
    pub fn new(repository: Arc<dyn DeliveryCatalogRepository>) -> Self {
        Self { repository }
    }

    pub async fn execute(
        &self,
        address: &DeliveryAddress,
    ) -> Result<Vec<DeliveryQuote>, GetDeliveryQuotesError> {
        let methods = self
            .repository
            .list_active_methods_with_coverage()
            .await
            .map_err(GetDeliveryQuotesError)?;
        Ok(quotes_for_address(address, methods))
    }
}

fn quotes_for_address(
    address: &DeliveryAddress,
    methods: Vec<DeliveryMethodWithCoverage>,
) -> Vec<DeliveryQuote> {
    let mut quotes = methods
        .into_iter()
        .filter(|entry| entry.method.is_active())
        .filter_map(|entry| {
            entry
                .rules
                .into_iter()
                .filter(|rule| rule.matches(address))
                .max_by_key(|rule| (rule.specificity(), rule.id()))
                .map(|rule| DeliveryQuote::from_match(&entry.method, &rule))
        })
        .collect::<Vec<_>>();

    // Currency is part of the sort key: fees in different currencies are never compared.
    quotes.sort_by(|left, right| {
        (
            left.currency(),
            left.max_delivery_days(),
            left.min_delivery_days(),
            left.delivery_method_code(),
        )
            .cmp(&(
                right.currency(),
                right.max_delivery_days(),
                right.min_delivery_days(),
                right.delivery_method_code(),
            ))
    });
    quotes
}

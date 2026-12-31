use chrono::{DateTime, Utc};
use diesel::prelude::*;
use uuid::Uuid;

#[derive(Debug, Queryable, Selectable)]
#[diesel(table_name = crate::schema::delivery_methods)]
#[diesel(check_for_backend(diesel::pg::Pg))]
pub struct DeliveryMethodRow {
    pub id: Uuid,
    pub code: String,
    pub title: String,
    pub fee_minor: i64,
    pub currency: String,
    pub min_delivery_days: i32,
    pub max_delivery_days: i32,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Insertable)]
#[diesel(table_name = crate::schema::delivery_methods)]
pub struct NewDeliveryMethodRow {
    pub id: Uuid,
    pub code: String,
    pub title: String,
    pub fee_minor: i64,
    pub currency: String,
    pub min_delivery_days: i32,
    pub max_delivery_days: i32,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<&crate::features::delivery::domain::DeliveryMethod> for NewDeliveryMethodRow {
    fn from(method: &crate::features::delivery::domain::DeliveryMethod) -> Self {
        Self {
            id: method.id(),
            code: method.code().to_owned(),
            title: method.title().to_owned(),
            fee_minor: method.fee_minor(),
            currency: method.currency().to_owned(),
            min_delivery_days: method.min_delivery_days(),
            max_delivery_days: method.max_delivery_days(),
            is_active: method.is_active(),
            created_at: method.created_at(),
            updated_at: method.updated_at(),
        }
    }
}

#[derive(Debug, Queryable, Selectable)]
#[diesel(table_name = crate::schema::delivery_coverage_rules)]
#[diesel(check_for_backend(diesel::pg::Pg))]
pub struct DeliveryCoverageRuleRow {
    pub id: Uuid,
    pub delivery_method_id: Uuid,
    pub country_code: String,
    pub region: Option<String>,
    pub city: Option<String>,
    pub postal_code_prefix: Option<String>,
    pub priority: i32,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Insertable)]
#[diesel(table_name = crate::schema::delivery_coverage_rules)]
pub struct NewDeliveryCoverageRuleRow {
    pub id: Uuid,
    pub delivery_method_id: Uuid,
    pub country_code: String,
    pub region: Option<String>,
    pub city: Option<String>,
    pub postal_code_prefix: Option<String>,
    pub priority: i32,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<&crate::features::delivery::domain::DeliveryCoverageRule> for NewDeliveryCoverageRuleRow {
    fn from(rule: &crate::features::delivery::domain::DeliveryCoverageRule) -> Self {
        Self {
            id: rule.id(),
            delivery_method_id: rule.delivery_method_id(),
            country_code: rule.country_code().to_owned(),
            region: rule.region().map(str::to_owned),
            city: rule.city().map(str::to_owned),
            postal_code_prefix: rule.postal_code_prefix().map(str::to_owned),
            priority: rule.priority(),
            is_active: rule.is_active(),
            created_at: rule.created_at(),
            updated_at: rule.updated_at(),
        }
    }
}

use uuid::Uuid;

use super::{DeliveryCoverageRule, DeliveryMethod};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeliveryQuote {
    delivery_method_id: Uuid,
    delivery_method_code: String,
    delivery_method_title: String,
    coverage_rule_id: Uuid,
    fee_minor: i64,
    currency: String,
    min_delivery_days: i32,
    max_delivery_days: i32,
}

impl DeliveryQuote {
    pub fn from_match(method: &DeliveryMethod, rule: &DeliveryCoverageRule) -> Self {
        Self {
            delivery_method_id: method.id(),
            delivery_method_code: method.code().to_owned(),
            delivery_method_title: method.title().to_owned(),
            coverage_rule_id: rule.id(),
            fee_minor: method.fee_minor(),
            currency: method.currency().to_owned(),
            min_delivery_days: method.min_delivery_days(),
            max_delivery_days: method.max_delivery_days(),
        }
    }

    pub fn delivery_method_id(&self) -> Uuid {
        self.delivery_method_id
    }
    pub fn delivery_method_code(&self) -> &str {
        &self.delivery_method_code
    }
    pub fn delivery_method_title(&self) -> &str {
        &self.delivery_method_title
    }
    pub fn coverage_rule_id(&self) -> Uuid {
        self.coverage_rule_id
    }
    pub fn fee_minor(&self) -> i64 {
        self.fee_minor
    }
    pub fn currency(&self) -> &str {
        &self.currency
    }
    pub fn min_delivery_days(&self) -> i32 {
        self.min_delivery_days
    }
    pub fn max_delivery_days(&self) -> i32 {
        self.max_delivery_days
    }
}

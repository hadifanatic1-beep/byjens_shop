use crate::features::delivery::domain::{DeliveryCoverageRule, DeliveryMethod};

#[derive(Debug, Clone)]
pub struct DeliveryMethodWithCoverage {
    pub method: DeliveryMethod,
    pub rules: Vec<DeliveryCoverageRule>,
}

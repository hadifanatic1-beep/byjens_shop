//! Delivery bounded context.
///
/// Delivery owns saved destinations, delivery methods, coverage rules and
/// deterministic delivery quotes. Account identity is referenced opaquely;
/// Auth remains the owner of customer accounts and profile data.
pub mod application;
pub mod domain;
pub mod infrastructure;
pub mod state;

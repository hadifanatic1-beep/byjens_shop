//! Delivery bounded context.
///
/// Delivery owns saved destinations and, in later slices, delivery methods,
/// coverage and price quotes. Account identity is referenced opaquely; Auth
/// remains the owner of customer accounts and profile data.
pub mod application;
pub mod domain;
pub mod infrastructure;
pub mod state;

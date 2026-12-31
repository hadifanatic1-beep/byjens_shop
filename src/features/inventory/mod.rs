//! Inventory bounded context. It owns warehouse stock and references
//! sellable identities only through an integration contract.
pub mod application;
pub mod domain;
pub mod infrastructure;
pub mod presentation;
pub mod state;

//! Cross-feature building blocks shared by all features.
//!
//! Nothing in here is owned by a single feature, and nothing here may
//! depend on a feature. Each module has exactly one job:
//!
//! - `kernel` — identities one feature owns but others only reference
//!   (for example `AttributeId`, referenced by `product`).
//! - `contracts` — data shapes that cross feature boundaries: the
//!   DTOs of consumer-defined ports.
//! - `patch` — `FieldPatch`, the application-layer vocabulary for
//!   partial updates: unchanged, clear, or set.
//! - `http` — HTTP presentation support: problem-details errors, the
//!   response envelope, extractors, and request-field types
//!   (`Nullable`, `Optional`, `Required`).
//! - `database` — the pooled Postgres connection type.
//! - `pagination` — list pagination primitives.
//! - `validation` — shared validation patterns.
//! - `macros` — crate-level helper macros.

pub mod contracts;
pub mod database;
pub mod http;
pub mod kernel;
pub mod macros;
pub mod pagination;
pub mod patch;
pub mod validation;

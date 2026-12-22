//! Re-export of the shared-kernel `AttributeId`.
//!
//! The identity lives in `shared::kernel` because other features (such
//! as `product`) reference attributes by id without depending on the
//! `attribute` feature. Keeping the re-export here preserves the
//! domain path `features::attribute::domain::AttributeId`.

pub use crate::shared::kernel::AttributeId;

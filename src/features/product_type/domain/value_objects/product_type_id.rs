//! Re-export of the shared-kernel `ProductTypeId`.
//!
//! The identity lives in `shared::kernel` because other features (such
//! as `product`) reference product types by id without depending on the
//! `product_type` feature. Keeping the re-export here preserves the
//! domain path `features::product_type::domain::ProductTypeId`.

pub use crate::shared::kernel::ProductTypeId;

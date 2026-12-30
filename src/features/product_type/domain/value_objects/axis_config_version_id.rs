//! Re-export of the shared-kernel `ProductTypeAxisConfigVersionId`.
//!
//! The identity lives in `shared::kernel` because the `product` feature
//! binds every product to the exact axis configuration version its
//! product type published at creation time — a reference, not a
//! dependency on product type internals. Keeping the alias here
//! preserves the domain path
//! `features::product_type::domain::AxisConfigVersionId`.

pub use crate::shared::kernel::ProductTypeAxisConfigVersionId as AxisConfigVersionId;

//! Compatibility shim: `CategoryId` now lives in the shared kernel
//! (because `product` references categories by id) and is re-exported
//! here so existing `category::domain::CategoryId` paths keep working.
//! There is exactly one definition of the type, in
//! `crate::shared::kernel`.

pub use crate::shared::kernel::CategoryId;

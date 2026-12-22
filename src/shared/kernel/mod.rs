//! Feature-agnostic identity value objects.
//!
//! An identifier such as [`AttributeId`] is a *name* for an entity that
//! one feature owns and other features only reference. It carries no
//! behaviour of the owning aggregate, so it belongs to the shared
//! kernel instead of the owning feature's domain: that is what lets a
//! consumer (for example `product`) refer to an attribute without
//! importing the `attribute` feature at all.
//!
//! The owning feature re-exports these types from its own domain, so
//! existing `features::attribute::domain::AttributeId` paths keep
//! working and there is still exactly one definition of each id.

pub mod attribute_id;
pub mod attribute_option_id;

pub use attribute_id::AttributeId;
pub use attribute_option_id::AttributeOptionId;

//! Data shapes that cross feature boundaries.
//!
//! A feature that consumes another feature's capability defines a
//! port in its own application layer; the data that port carries is
//! defined once here instead of in either feature, so the consumer
//! never imports the provider's application (or domain) types and
//! the provider never imports the consumer's.

mod attribute_values;

pub use attribute_values::{
    AttributeValueCandidate, AttributeValueRejection, ValidatedAttributeValue,
};

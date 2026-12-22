//! Application-layer building blocks shared by features.
//!
//! Nothing in here knows about HTTP: these types describe *intent*
//! (a field that may be left untouched, cleared, or set) and are the
//! vocabulary use cases and commands speak. Presentation translates
//! its own wire representation into them.

pub mod patch;

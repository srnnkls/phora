//! Projection: pure offer-selection, take-resolution, and collapse algorithms
//! that project a source inventory onto the deployed materialization set.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]

pub mod build;
pub mod collapse;
pub mod diagnostic;
pub mod model;
pub mod offer;
pub mod take;

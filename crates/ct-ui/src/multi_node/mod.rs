//! Multi-node editing container: four-concept selection model, target
//! adjudication, paging, section records and presentation propagation.
//!
//! Spec: `docs/rust/spec/multi-node-edit.md` v1.0.
//!
//! - [`model`]: selection snapshot, action routing, page state, lifecycle
//!   guards.
//! - [`sections`]: per-section records and resident instance selection.
//! - [`paging`]: page size, restricted-layout constants and labels.

pub mod model;
pub mod paging;
pub mod sections;

pub use model::{ActionKind, MultiNodeModel, PresentationPrefs, SelectionSnapshot, Target};
pub use sections::SectionRecord;

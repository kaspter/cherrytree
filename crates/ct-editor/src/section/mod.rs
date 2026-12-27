//! Section view binding and per-node history cache for multi-node editing.
//!
//! Spec: `docs/rust/spec/multi-node-edit.md` v1.0.
//!
//! - [`binding`]: one section record, opaque view handle, read-only action gate.
//! - [`cache`]: per-node bindings, T5.2 lifecycle hooks, isolated undo/redo
//!   stacks.
//!
//! GPUI/History types do not leak into core; the section layer exposes only
//! numeric handles and core ids.

pub mod binding;
pub mod cache;

pub use binding::{EditKind, SectionBinding, SectionError, ViewHandle};
pub use cache::SectionViewCache;

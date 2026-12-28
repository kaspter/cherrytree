//! Preferences dialog pure-logic layer (T6.1).
//!
//! Display-free descriptors, model and controller for the 12 upstream
//! preference pages. GPUI view assembly belongs to T6.2; this module only
//! carries static descriptors, validated config deltas and controller state.

mod controller;
mod model;
mod registry;
#[cfg(test)]
mod tests;
mod value;

pub use controller::PrefController;
pub use model::PrefModel;
pub use registry::{PAGES, PrefGroup, PrefItem, PrefPage, items, lookup};
pub use value::{PrefError, PrefKind, PrefValue, RestartFlags, StringRule};

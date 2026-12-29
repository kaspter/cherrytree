//! Read-only rendering pipeline: ct-core document → render model → gpui-rich.
//!
//! * [`model`] — pure Rust projection, no GPUI types, headless testable.
//! * [`style_map`] — core span/node attributes → gpui-rich inline/block styles.
//! * [`table_grid`] — raw table XML snippet → plain text grid.
//! * [`builder`] — render model → gpui-rich `Document`.
//! * [`pane`] — hosted GPUI view over the built document.

pub mod builder;
pub mod editable;
pub mod model;
pub mod pane;
pub mod style_map;
pub mod table_grid;

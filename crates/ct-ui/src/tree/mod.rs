//! Tree sidebar (T4.2): model projection, selection model, stock icon
//! resolution, drag-and-drop semantics and the GPUI read-only tree view.
//!
//! The pure modules (`model`, `selection`, `icons`, `dnd`) are display-free and
//! unit-tested headless; only [`view`] touches GPUI types. Specification:
//! `docs/rust/spec/tree-sidebar.md` v1.0.
//!
//! Upstream references: `out/oracle-src/src/ct/ct_treestore.cc/.h`,
//! `ct_main_win.cc`, `ct_main_win_events.cc`,
//! `ct_main_win_multi_node_events.cc`, `MULTI_NODE_EDITOR.md`.

pub mod dnd;
pub mod icons;
pub mod model;
pub mod selection;
pub mod view;

pub use dnd::{DndError, DropIntent, DropPosition, ResolvedDrop, moving_roots, resolve_drop};
pub use icons::{NodeIconMode, TreeIconConfig, aux_icon, icon_bytes, primary_icon};
pub use model::{Row, ancestor_chain, descendant_counts, visible_rows};
pub use selection::SelectionModel;
pub use view::TreeView;

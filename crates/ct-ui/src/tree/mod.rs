//! Tree sidebar (T4.2 / M9 T9.2): model projection, selection model, stock
//! icon resolution, drag-and-drop semantics, display-free node operations
//! and the GPUI interactive tree view.
//!
//! The pure modules (`model`, `selection`, `icons`, `dnd`, `ops`) are
//! display-free and unit-tested headless; only [`view`] touches GPUI types.
//! Specification: `docs/rust/spec/tree-sidebar.md` v1.0,
//! `docs/rust/spec/m9-tree-edit.md` §4.1.
//!
//! Upstream references: `out/oracle-src/src/ct/ct_treestore.cc/.h`,
//! `ct_main_win.cc`, `ct_main_win_events.cc`,
//! `ct_main_win_multi_node_events.cc`, `MULTI_NODE_EDITOR.md`.

pub mod dnd;
pub mod icons;
pub mod model;
pub mod ops;
pub mod selection;
pub mod view;

pub use dnd::{DndError, DropIntent, DropPosition, ResolvedDrop, moving_roots, resolve_drop};
pub use icons::{NodeIconMode, TreeIconConfig, aux_icon, icon_bytes, primary_icon};
pub use model::{
    Row, TreeFilter, ancestor_chain, descendant_counts, first_match, match_count, visible_rows,
    visible_rows_filtered,
};
pub use ops::{TreeOp, TreeOpContext, TreeOpError, TreeOpResult, apply_tree_op};
pub use selection::SelectionModel;
pub use view::{
    ActionCallback, RenameKey, RenameState, SelectCallback, SelectMode, TreeAction, TreeKeyCommand,
    TreeView, drop_position_at, map_rename_key, map_tree_key,
};

#![forbid(unsafe_code)]

//! Editor engine: gpui-rich binding, tables, codeboxes, lists, images, clipboard.

pub mod bridge;
pub mod render;
pub mod txn;

pub use bridge::{core_to_rich, rich_to_core};
pub use render::model::{BaseStyle, RenderBlock, RenderNode, RenderObject};
pub use render::pane::ReadonlyPane;
pub use txn::{Savepoint, TxnController};

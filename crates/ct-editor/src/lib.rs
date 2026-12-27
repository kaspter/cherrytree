#![forbid(unsafe_code)]

//! Editor engine: gpui-rich binding, tables, codeboxes, lists, images, clipboard.

pub mod bridge;
pub mod render;
pub mod table_edit;
pub mod table_service;

pub use bridge::{core_to_rich, rich_to_core};
pub use render::model::{BaseStyle, RenderBlock, RenderNode, RenderObject};
pub use render::pane::ReadonlyPane;
pub use table_edit::{CellPos, NavDir, TableEditError, TableGrid};
pub use table_service::{TableChange, TableEditService, TableHost, TableHostView};

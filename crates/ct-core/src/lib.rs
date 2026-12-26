//! Core document model for the Rust CherryTree reimplementation.
//!
//! This crate is pure data and invariants: no filesystem, clock, process,
//! network, GUI, or `unsafe` code. Storage/format crates translate `.ctb` /
//! `.ctd` / multifile payloads into these types. The frozen contract lives in
//! `docs/rust/spec/core-model.md`.
#![forbid(unsafe_code)]

mod anchor;
mod bits;
mod content;
mod document;
mod error;
mod node;
mod node_id;

pub use anchor::{
    AnchorExpandedState, AnchorKind, AnchoredObject, CodeBox, EmbeddedFile, ImageAnchor,
    ImageLatex, ImagePng, Justification, LinkObject, Table,
};
pub use bits::{IsRichtxtBits, IsRoBits, LevelBits, Rgb24};
pub use content::{Block, FontFamily, NodeContent, SpanStyle, TextScale, TextSpan, Weight};
pub use document::{Bookmark, Document, NodeEntry, NodeTree, StorageKind};
pub use error::CoreError;
pub use node::{NodeData, PLAIN_TEXT_SYNTAX, RICH_TEXT_SYNTAX};
pub use node_id::NodeId;

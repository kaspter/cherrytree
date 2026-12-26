//! CherryTree storage markup ↔ `ct-core` document model conversion.
//!
//! This crate projects the node rich-text markup (the `<rich_text>` slot
//! sequence stored in `.ctd` XML and `.ctb` `node.txt`) into the frozen
//! `ct-core` model ([`ct_core::NodeContent`] / [`ct_core::Block`] /
//! [`ct_core::TextSpan`] / [`ct_core::SpanStyle`]) and serializes the
//! normalized model back to canonical markup.
//!
//! The recognized properties and their token values are listed in
//! [`token_table`]; link property values are structured via [`LinkTarget`].

#![forbid(unsafe_code)]

mod error;
mod link;
mod markup;
mod token;

pub use error::FormatError;
pub use link::LinkTarget;
pub use markup::{parse_node_markup, render_node_markup};
pub use token::{LINK_TYPES, TAG_PROPERTIES, TokenDef, token_table};

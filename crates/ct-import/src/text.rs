//! Plain text importer (spec §6.2).
//!
//! The decoded UTF-8 text becomes a single plain-text node; the node name is the
//! file stem. No inline markup is recognized.

use std::path::Path;

use ct_core::NodeContent;

use crate::common::{RawNode, Syntax, read_utf8};
use crate::error::{ImportError, ImportWarning};

/// Import a plain text file as a single plain-text node.
pub fn import_plain_text_file(
    path: &Path,
    warnings: &mut Vec<ImportWarning>,
) -> Result<RawNode, ImportError> {
    let text = read_utf8(path)?;
    let name = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Plain Text")
        .to_owned();
    let _ = warnings;
    let content = NodeContent::from_plain_text(text);
    Ok(RawNode::new(name, Syntax::Plain).with_content(content))
}

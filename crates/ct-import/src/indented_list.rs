//! Indented plain-text outline importer (spec §6.8).
//!
//! Leading spaces/tabs determine the level; a gap greater than one level is
//! bridged by placeholder empty-name nodes.

use std::path::Path;

use crate::common::{RawNode, read_utf8};
use crate::error::{ImportError, ImportWarning};
use crate::mempad::{Page, pages_to_nodes};

/// Import an indented outline file. The upstream "Root" wrapper is discarded.
pub fn import_file(
    path: &Path,
    warnings: &mut Vec<ImportWarning>,
) -> Result<Vec<RawNode>, ImportError> {
    let text = read_utf8(path)?;
    let _ = warnings;
    let mut pages: Vec<Page> = Vec::new();
    let mut max_level = 0;
    for row in text.split('\n') {
        let row = row.strip_suffix('\r').unwrap_or(row);
        if row.is_empty() {
            continue;
        }
        let mut level: i32 = 1;
        let mut title = row;
        while let Some(rest) = title.strip_prefix(' ').or_else(|| title.strip_prefix('\t')) {
            level += 1;
            title = rest;
        }
        if title.is_empty() {
            continue;
        }
        while level.saturating_sub(max_level) > 1 {
            max_level += 1;
            pages.push(Page {
                level: max_level,
                name: String::new(),
                contents: String::new(),
            });
        }
        if level > max_level {
            max_level = level;
        }
        pages.push(Page {
            level,
            name: title.to_owned(),
            contents: String::new(),
        });
    }
    Ok(pages_to_nodes(&pages, 0))
}

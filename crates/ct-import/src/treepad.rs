//! Treepad outline importer (spec §6.9).
//!
//! State machine: `<node>` marker → node name → numeric level → body until
//! `<end node>`. The upstream "Root" wrapper is discarded.

use std::path::Path;

use crate::common::{RawNode, read_utf8};
use crate::error::{ImportError, ImportWarning};
use crate::mempad::{Page, pages_to_nodes};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    WaitingTag,
    WaitingName,
    WaitingLevel,
    CollectingContent,
}

/// Import a Treepad outline file.
pub fn import_file(
    path: &Path,
    warnings: &mut Vec<ImportWarning>,
) -> Result<Vec<RawNode>, ImportError> {
    let text = read_utf8(path)?;
    let _ = warnings;

    let mut state = State::WaitingTag;
    let mut pages: Vec<Page> = Vec::new();
    for raw in text.split('\n') {
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        match state {
            State::WaitingTag => {
                if line.starts_with("<node>") {
                    state = State::WaitingName;
                }
            }
            State::WaitingName => {
                pages.push(Page {
                    level: 0,
                    name: line.to_owned(),
                    contents: String::new(),
                });
                state = State::WaitingLevel;
            }
            State::WaitingLevel => {
                if line.bytes().all(|b| b.is_ascii_digit()) && !line.is_empty() {
                    let level: i32 = line.parse().map_err(|_| {
                        ImportError::invalid_data(path, "Treepad level is out of range")
                    })?;
                    pages.last_mut().expect("node exists before level").level = level;
                    state = State::CollectingContent;
                } else {
                    let last = pages.last_mut().expect("node exists");
                    last.name.push(' ');
                    last.name.push_str(line);
                }
            }
            State::CollectingContent => {
                if line.starts_with("<end node>") {
                    state = State::WaitingTag;
                } else {
                    let last = pages.last_mut().expect("node exists before body");
                    last.contents.push_str(line);
                    last.contents.push('\n');
                }
            }
        }
    }
    Ok(pages_to_nodes(&pages, 0))
}

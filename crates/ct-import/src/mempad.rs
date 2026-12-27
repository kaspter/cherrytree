//! Mempad binary `.lst` importer (spec §6.7).
//!
//! Layout: `MeMpAd` header byte + encoding byte + page number, then null-separated
//! `(name, contents)` pairs; the level byte is the first character of the name
//! segment. The dummy upstream "Root" wrapper is discarded; its pages become
//! top-level nodes.

use std::path::Path;

use ct_core::NodeContent;

use crate::common::{RawNode, Syntax, read_bytes};
use crate::error::{ImportError, ImportWarning};

pub(crate) struct Page {
    pub(crate) level: i32,
    pub(crate) name: String,
    pub(crate) contents: String,
}

/// Import a Mempad `.lst` file.
pub fn import_mempad_file(
    path: &Path,
    warnings: &mut Vec<ImportWarning>,
) -> Result<Vec<RawNode>, ImportError> {
    let bytes = read_bytes(path)?;
    let text = String::from_utf8(bytes)
        .map_err(|_| ImportError::decode(path, "Mempad payload is not valid UTF-8"))?;
    let mut strings: Vec<&str> = text.split('\0').collect();
    // A trailing NUL leaves an empty final segment; discard it (split_terminator semantics).
    if let Some(last) = strings.last()
        && last.is_empty()
    {
        strings.pop();
    }
    if strings.len() < 3 {
        return Err(ImportError::invalid_data(
            path,
            "missing Mempad header pairs",
        ));
    }
    let header = strings[0];
    if !header.starts_with("MeMpAd") {
        return Err(ImportError::invalid_data(
            path,
            "not a Mempad file (bad magic)",
        ));
    }
    if header.chars().nth(6) == Some(' ') {
        warnings.push(ImportWarning::new(
            "legacy_encoding",
            "Mempad header marks a non-UTF-8 encoding; body decoded as UTF-8",
        ));
    }
    let pages = parse_pairs(&strings[2..], path)?;
    Ok(pages_to_nodes(&pages, 0))
}

fn parse_pairs(segments: &[&str], path: &Path) -> Result<Vec<Page>, ImportError> {
    let mut pages = Vec::new();
    let mut i = 0;
    while i + 1 < segments.len() {
        let name_seg = segments[i];
        let contents_seg = segments[i + 1];
        if name_seg.is_empty() {
            return Err(ImportError::invalid_data(
                path,
                "unexpected empty Mempad name segment",
            ));
        }
        let level = name_seg.as_bytes()[0] as i32;
        let name = String::from_utf8(name_seg.as_bytes()[1..].to_owned())
            .map_err(|_| ImportError::decode(path, "Mempad node name is not valid UTF-8"))?;
        pages.push(Page {
            level,
            name,
            contents: contents_seg.to_owned(),
        });
        i += 2;
    }
    if segments.len() % 2 == 1 {
        return Err(ImportError::invalid_data(
            path,
            "trailing Mempad contents without a name",
        ));
    }
    Ok(pages)
}

/// Build the node tree: children are the following pages at `parent_level + 1`
/// until a page returns to the parent's level.
pub(crate) fn pages_to_nodes(pages: &[Page], parent_level: i32) -> Vec<RawNode> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < pages.len() {
        let page = &pages[i];
        if page.level == parent_level + 1 {
            let end = pages[i + 1..]
                .iter()
                .position(|p| p.level == page.level)
                .map(|k| i + 1 + k)
                .unwrap_or(pages.len());
            let children = pages_to_nodes(&pages[i + 1..end], page.level);
            let mut node = RawNode::new(page.name.clone(), Syntax::Plain)
                .with_content(NodeContent::from_plain_text(page.contents.clone()));
            node.children = children;
            out.push(node);
            i = end;
        } else {
            i += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pairs_require_even_segments() {
        let path = std::path::Path::new("/tmp/x.lst");
        assert!(parse_pairs(&["a", "b", "c"], path).is_err());
    }
}

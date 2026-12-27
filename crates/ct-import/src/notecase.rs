//! NoteCase HTML export importer (spec §6.12).
//!
//! Notes are separated by `<DT style="font-weight: bold;"><A name="22 chars"></A>`;
//! the capture text between `</A>` and `</DT>` is the note name, and the following
//! HTML fragment is the note body. The wrapper "NoteCase Root" node is discarded.

use std::path::Path;

use crate::common::{RawNode, Syntax, read_utf8};
use crate::error::{ImportError, ImportWarning};
use crate::html::parse_html;

const ANCHOR: &str = "<A name=\"";
const ANCHOR_CLOSE: &str = "\"></A>";

/// Import a NoteCase HTML file; the upstream "NoteCase Root" wrapper is discarded (spec §3.2).
pub fn import_file(
    path: &Path,
    warnings: &mut Vec<ImportWarning>,
) -> Result<Vec<RawNode>, ImportError> {
    let text = read_utf8(path)?;
    let nodes = split_notecase(&text);
    let mut roots: Vec<RawNode> = Vec::new();
    for (name, contents) in nodes {
        let content = parse_html(contents, warnings);
        roots.push(RawNode::new(name, Syntax::Rich).with_content(content));
    }
    Ok(roots)
}

fn split_notecase(input: &str) -> Vec<(String, &str)> {
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(rel) = input[from..].find("<DT") {
        let dt = from + rel;
        let after = &input[dt..];
        let Some(a_pos) = after.find(ANCHOR) else {
            break;
        };
        let after_a = a_pos + ANCHOR.len();
        let Some(close) = after[after_a..].find('"') else {
            break;
        };
        let hash = &after[after_a..after_a + close];
        if hash.len() != 22 {
            from = dt + 4;
            continue;
        }
        let after_hash = after_a + close;
        if !after[after_hash..].starts_with(ANCHOR_CLOSE) {
            from = dt + 4;
            continue;
        }
        let after_close = after_hash + ANCHOR_CLOSE.len();
        let Some(end_dt) = after[after_close..].find("</DT>") else {
            break;
        };
        let name = after[after_close..after_close + end_dt].trim().to_owned();
        let contents_start = dt + after_close + end_dt + "</DT>".len();
        let next = input[contents_start..]
            .find("<DT")
            .map(|p| contents_start + p);
        let contents = match next {
            Some(n) => &input[contents_start..n],
            None => &input[contents_start..],
        };
        out.push((name, contents));
        from = contents_start;
    }
    out
}

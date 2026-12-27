//! RedNotebook HTML export importer (spec §6.11).
//!
//! Pages are split at `<p><span id="YYYY-MM-DD"></span></p>` markers; the first
//! preamble segment is discarded. Each page takes its name from the first `<h1>`,
//! and its body is parsed by the shared HTML parser.

use std::path::Path;

use crate::common::{RawNode, Syntax, read_utf8};
use crate::error::{ImportError, ImportWarning};
use crate::html::{parse_html, split_first_h1};

/// Import a RedNotebook HTML file; the upstream "RedNotebook Root" wrapper is discarded (spec §3.2).
pub fn import_file(
    path: &Path,
    warnings: &mut Vec<ImportWarning>,
) -> Result<Vec<RawNode>, ImportError> {
    let text = read_utf8(path)?;
    let pages = split_rednotebook(&text);
    let mut roots: Vec<RawNode> = Vec::new();
    for page in pages {
        let (title, body) = split_first_h1(page);
        let name = title.unwrap_or_else(|| "?".to_owned());
        let content = parse_html(&body, warnings);
        roots.push(RawNode::new(name, Syntax::Rich).with_content(content));
    }
    Ok(roots)
}

/// Split at date markers; returns the page segments (preamble already removed).
fn split_rednotebook(input: &str) -> Vec<&str> {
    let cuts = marker_positions(input);
    if cuts.is_empty() {
        return Vec::new();
    }
    let mut pages = Vec::new();
    let mut start = cuts[0];
    for &next in cuts.iter().skip(1) {
        pages.push(&input[start..next]);
        start = next;
    }
    pages.push(&input[start..]);
    pages
}

fn marker_positions(input: &str) -> Vec<usize> {
    let mut cuts = Vec::new();
    let mut from = 0;
    while let Some(rel) = input[from..].find("<span id=\"") {
        let at = from + rel;
        let after_id = at + "<span id=\"".len();
        let Some(end_quote) = input[after_id..].find('"') else {
            from = after_id;
            continue;
        };
        let date = &input[after_id..after_id + end_quote];
        if !is_valid_date(date) {
            from = after_id + end_quote;
            continue;
        }
        let after_span = after_id + end_quote;
        if !input[after_span..].starts_with("\"></span>") {
            from = after_span;
            continue;
        }
        // Back up to the wrapping <p start.
        let cut = input[..at].rfind("<p>").unwrap_or(at);
        cuts.push(cut);
        from = after_span + "\"></span>".len();
    }
    cuts
}

fn is_valid_date(date: &str) -> bool {
    let mut parts = date.split('-');
    let (Some(year), Some(month), Some(day)) = (parts.next(), parts.next(), parts.next()) else {
        return false;
    };
    if year.len() != 4 || !year.bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }
    let Ok(month) = month.parse::<i32>() else {
        return false;
    };
    let Ok(day) = day.parse::<i32>() else {
        return false;
    };
    (1..=12).contains(&month) && (1..=31).contains(&day)
}

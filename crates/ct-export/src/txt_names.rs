//! Filename sanitization, portable stems, deduplication and byte truncation.
//!
//! Aligned with upstream `ct_misc_utils.cc`: `clean_from_chars_not_for_filename`,
//! `get_portable_filename`, `get_unique_export_stem` and `get_node_hierarchical_name`
//! (spec §2.5). No third-party Unicode normalization crate is available in the
//! baseline; the deduplication key below uses an ASCII case-fold approximation,
//! see spec §8.2 item 5 for the registered deviation.

use std::collections::HashSet;

use ct_core::{NodeId, NodeTree};

/// Upstream `CtConst::MAX_FILE_NAME_LEN` (bytes reserved for the stem).
const MAX_FILE_NAME_LEN: usize = 142;

/// Export file extension, kept for stem length accounting.
const EXTENSION: &str = ".txt";

/// Replace `/` and `\` with `-`; drop the characters forbidden in file names;
/// trim surrounding whitespace; turn remaining spaces into `_`.
pub fn clean_from_chars_not_for_filename(name: &str) -> String {
    let mut cleaned = String::with_capacity(name.len());
    for ch in name.chars() {
        match ch {
            '/' | '\\' => cleaned.push('-'),
            '*' | '?' | ':' | '<' | '>' | '|' | '"' | '\n' | '\r' => {}
            other => cleaned.push(other),
        }
    }
    cleaned = cleaned.trim().to_owned();
    cleaned.replace(' ', "_")
}

/// Whether `name` is a Windows reserved device name (compared before the dot).
fn is_windows_reserved(name: &str) -> bool {
    let base = name.split('.').next().unwrap_or("");
    let base = base.trim_end_matches(' ');
    let upper = base.to_ascii_uppercase();
    if matches!(upper.as_str(), "CON" | "PRN" | "AUX" | "NUL") {
        return true;
    }
    let port = upper
        .strip_prefix("COM")
        .or_else(|| upper.strip_prefix("LPT"));
    match port {
        Some(port) => port.len() == 1 && (b'1'..=b'9').contains(&port.as_bytes()[0]),
        None => false,
    }
}

/// Drop trailing dots/spaces (Windows silently removes them); protect reserved
/// device names with a leading `_`; an empty result becomes `_`.
fn make_portable(mut name: String) -> String {
    while name.ends_with('.') || name.ends_with(' ') {
        name.pop();
    }
    if name.is_empty() {
        return "_".to_owned();
    }
    if is_windows_reserved(&name) {
        name = format!("_{name}");
    }
    name
}

/// Sanitize a single node name into a portable file name component.
pub fn portable_filename(name: &str) -> String {
    let mut name = clean_from_chars_not_for_filename(name);
    name.retain(|ch| !(ch < '\u{20}' || ch == '\u{7F}'));
    make_portable(name)
}

/// Truncate a UTF-8 string to `max_bytes`, never splitting a multi-byte scalar.
/// `keep_tail` keeps the trailing end (upstream `utf8_truncate`, keep tail).
fn utf8_truncate(text: &str, max_bytes: usize, keep_tail: bool) -> String {
    if text.len() <= max_bytes {
        return text.to_owned();
    }
    let bytes = text.as_bytes();
    let is_continuation = |pos: usize| (bytes[pos] & 0xC0) == 0x80;
    if keep_tail {
        let mut start = text.len() - max_bytes;
        while start < text.len() && is_continuation(start) {
            start += 1;
        }
        return text[start..].to_owned();
    }
    let mut end = max_bytes;
    while end > 0 && is_continuation(end) {
        end -= 1;
    }
    text[..end].to_owned()
}

/// Truncate then re-apply the portable rules; the reserved-name prefix may
/// require a second cut.
fn truncate_portable(name: &str, max_bytes: usize, keep_tail: bool) -> String {
    let truncated = make_portable(utf8_truncate(name, max_bytes, keep_tail));
    if truncated.len() <= max_bytes {
        return truncated;
    }
    make_portable(utf8_truncate(&truncated, max_bytes, false))
}

/// Case-fold + normalize key used to detect stem collisions.
///
/// Baseline lacks `unicode-normalization`/`unicode-casefold`; this uses
/// `to_lowercase()` as the approximation registered in spec §8.2 item 5.
fn filename_key(name: &str) -> String {
    name.to_lowercase()
}

/// Produce a unique file stem inside one target folder, registering both the
/// stem and the `stem + extension` slot so file/folder name collisions are
/// detected. Collisions get ` (1)`, ` (2)`, … suffixes.
pub fn unique_export_stem(name: &str, used: &mut HashSet<String>, keep_tail: bool) -> String {
    let portable = portable_filename(name);
    let max_stem_bytes = MAX_FILE_NAME_LEN.saturating_sub(EXTENSION.len());
    let mut counter: u32 = 0;
    loop {
        let suffix = if counter == 0 {
            String::new()
        } else {
            format!(" ({counter})")
        };
        let max_base = max_stem_bytes.saturating_sub(suffix.len()).max(1);
        let stem = truncate_portable(&portable, max_base, keep_tail) + &suffix;
        let folder_key = filename_key(&stem);
        let file_key = filename_key(&format!("{stem}{EXTENSION}"));
        if !used.contains(&folder_key) && !used.contains(&file_key) {
            used.insert(folder_key);
            used.insert(file_key);
            return stem;
        }
        counter += 1;
    }
}

/// Build the root-to-leaf hierarchical name used by flat directory exports.
///
/// Ancestor names are trimmed and joined with `--`; when `trail_id` is set the
/// node id is appended before sanitization. The result is truncated to
/// [`MAX_FILE_NAME_LEN`] bytes keeping the tail (upstream
/// `get_node_hierarchical_name`).
pub fn hierarchical_name(tree: &NodeTree, id: NodeId, trail_id: bool) -> String {
    let mut names: Vec<String> = Vec::new();
    let mut current = id;
    while let Some(entry) = tree.get(current) {
        names.push(entry.data.name.trim().to_owned());
        match tree.parent_of(current) {
            Ok(parent) if !parent.is_root() => current = parent,
            _ => break,
        }
    }
    names.reverse();
    let mut joined = names.join("--");
    if trail_id {
        joined.push_str(&format!("_{id}"));
    }
    joined = clean_from_chars_not_for_filename(&joined);
    if joined.len() > MAX_FILE_NAME_LEN {
        joined = joined[joined.len() - MAX_FILE_NAME_LEN..].to_owned();
    }
    joined
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_drops_forbidden_chars_and_underscores_spaces() {
        assert_eq!(
            clean_from_chars_not_for_filename("a/b\\c*d?e:f<g>h|i\"j\nk\rl "),
            "a-b-cdefghijkl"
        );
    }

    #[test]
    fn control_chars_are_removed() {
        assert_eq!(portable_filename("a\u{0000}b\u{007F}c"), "abc");
    }

    #[test]
    fn reserved_device_names_get_prefix() {
        assert_eq!(portable_filename("CON"), "_CON");
        assert_eq!(portable_filename("con.txt"), "_con.txt");
        assert_eq!(portable_filename("COM1"), "_COM1");
        assert_eq!(portable_filename("LPT9"), "_LPT9");
        assert_eq!(portable_filename("COM20"), "COM20");
        assert_eq!(portable_filename("not_reserved"), "not_reserved");
    }

    #[test]
    fn empty_name_becomes_underscore() {
        assert_eq!(portable_filename("   "), "_");
        assert_eq!(portable_filename("///"), "---");
    }

    #[test]
    fn duplicate_stems_get_suffix() {
        let mut used = HashSet::new();
        assert_eq!(unique_export_stem("dup", &mut used, true), "dup");
        assert_eq!(unique_export_stem("Dup", &mut used, true), "Dup (1)");
        assert_eq!(unique_export_stem("dup", &mut used, true), "dup (2)");
    }

    #[test]
    fn truncation_keeps_tail_and_respects_scalar_boundary() {
        let long = "йцукенгшщз".repeat(30);
        let truncated = truncate_portable(&long, 142, true);
        assert!(truncated.len() <= 142);
        assert!(long.ends_with(truncated.as_str()));
    }
}

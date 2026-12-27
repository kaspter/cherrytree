//! Replacement over matched search results (spec §4).

use ct_core::{Document, NodeEntry, NodeId};

use crate::matching::{
    MatchField, MatchLocation, SearchError, SearchMatch, resolve_effective_entry,
};
use crate::options::SearchOptions;

/// Resolve the mutable effective entry: a shared alias writes back to its
/// master entry when the master exists; a dangling master falls back to the
/// entry itself (upstream `set_node_name` / master buffer resolution).
fn resolve_effective_entry_mut(doc: &mut Document, id: NodeId) -> Option<&mut NodeEntry> {
    let master = doc.node(id).and_then(|entry| entry.shared_master_id);
    match master {
        Some(master_id) if doc.node(master_id).is_some() => doc.node_mut(master_id),
        _ => doc.node_mut(id),
    }
}

/// Outcome of a replacement pass.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReplaceReport {
    /// Matches actually replaced.
    pub replaced: usize,
    /// Matches skipped because the node is read-only.
    pub skipped_readonly: usize,
    /// Matches skipped because the field is not replaceable in v1 (spec §4.1).
    pub skipped_unsupported: usize,
}

/// Whether `field` can be replaced in v1 at all (spec §4.1).
fn field_is_replaceable(field: MatchField) -> bool {
    matches!(
        field,
        MatchField::NodeName
            | MatchField::Content
            | MatchField::CodeBoxText
            | MatchField::LinkTarget
            | MatchField::ImagePngLinkTarget
    )
}

/// Whether the link-target replacement switch enables link rewriting.
fn link_targets_enabled(options: &SearchOptions) -> bool {
    options.replace_in_link_targets
}

/// Classified kind of a raw link property value, approximated by prefix
/// without the `ct-format` crate (spec §7 fallback).
enum LinkKind {
    /// `webs <url>`: the URL tail is replaceable.
    Webs,
    /// `node <id> [anchor…]`: the anchor tail is replaceable, the id is kept.
    NodeAnchor,
    /// File/Fold base64 payload, malformed, or unknown prefix: not replaceable.
    Unsupported,
}

fn classify_link(raw: &str) -> LinkKind {
    if let Some(tail) = raw.strip_prefix("webs ") {
        if tail.chars().any(|c| !c.is_whitespace()) {
            return LinkKind::Webs;
        }
        return LinkKind::Unsupported;
    }
    if let Some(tail) = raw.strip_prefix("node ") {
        let id = tail.split(' ').next().unwrap_or("");
        if id.parse::<i64>().is_ok() {
            return LinkKind::NodeAnchor;
        }
        return LinkKind::Unsupported;
    }
    LinkKind::Unsupported
}

/// Replace every non-overlapping occurrence of `query` in `text` with `repl`,
/// honoring the comparison options (case / boundaries). Literal replacement,
/// no regex backreferences (spec §5).
fn replace_all_in_str(text: &str, query: &str, repl: &str, options: &SearchOptions) -> String {
    let text_chars: Vec<char> = text.chars().collect();
    let spans = crate::matching::scan_public(text, query, options);
    let mut out: Vec<char> = Vec::new();
    let mut cursor = 0usize;
    for (start, end) in spans {
        out.extend(text_chars[cursor..start].iter().copied());
        out.extend(repl.chars());
        cursor = end;
    }
    out.extend(text_chars[cursor..].iter().copied());
    out.into_iter().collect()
}

/// Rewrite a raw link property value, replacing the query inside the replaceable
/// tail (spec §4.5). File/Fold/Unknown values are reported as unsupported.
/// `field` records the originating match field in the unsupported error so the
/// caller can distinguish a span link from an image PNG link.
fn replace_link_raw(
    raw: &str,
    query: &str,
    repl: &str,
    options: &SearchOptions,
    field: MatchField,
) -> Result<String, SearchError> {
    match classify_link(raw) {
        LinkKind::Webs => {
            let tail = raw.strip_prefix("webs ").unwrap_or("");
            let new_tail = replace_all_in_str(tail, query, repl, options);
            Ok(format!("webs {new_tail}"))
        }
        LinkKind::NodeAnchor => {
            let tail = raw.strip_prefix("node ").unwrap_or("");
            let mut parts = tail.splitn(2, ' ');
            let id = parts.next().unwrap_or("");
            let anchor = parts.next().unwrap_or("");
            let new_anchor = replace_all_in_str(anchor, query, repl, options);
            if new_anchor.is_empty() {
                Ok(format!("node {id}"))
            } else {
                Ok(format!("node {id} {new_anchor}"))
            }
        }
        LinkKind::Unsupported => Err(SearchError::ReplaceUnsupported(field)),
    }
}

/// Replace one matched occurrence in node body spans (spec §4.2).
fn replace_in_content(
    content: &mut ct_core::NodeContent,
    m: &SearchMatch,
    repl: &str,
) -> Result<(), SearchError> {
    let plain_before = content.plain_text();
    let before_chars: Vec<char> = plain_before.chars().collect();
    if m.end > before_chars.len() || m.start >= m.end {
        return Err(SearchError::MatchNotFound);
    }
    let current: String = before_chars[m.start..m.end].iter().collect();
    if current != m.matched_text {
        return Err(SearchError::MatchNotFound);
    }

    // Segments: (block, span, scalar offset, scalar length).
    let mut segs: Vec<(usize, usize, usize, usize)> = Vec::new();
    let mut acc = 0usize;
    for (block_idx, block) in content.blocks.iter().enumerate() {
        for (span_idx, span) in block.spans.iter().enumerate() {
            let len = span.text.chars().count();
            segs.push((block_idx, span_idx, acc, len));
            acc += len;
        }
    }

    let first = segs
        .iter()
        .position(|&(_, _, off, len)| m.start >= off && m.start < off + len)
        .ok_or(SearchError::MatchNotFound)?;
    let last = segs
        .iter()
        .position(|&(_, _, off, len)| m.end > off && m.end <= off + len)
        .ok_or(SearchError::MatchNotFound)?;

    let (first_b, first_s, first_off, _) = segs[first];
    let (last_b, last_s, last_off, _) = segs[last];

    let first_pre: String = content.blocks[first_b].spans[first_s]
        .text
        .chars()
        .take(m.start - first_off)
        .collect();
    let last_post: String = content.blocks[last_b].spans[last_s]
        .text
        .chars()
        .skip(m.end - last_off)
        .collect();

    if first == last {
        let new_text = format!("{first_pre}{repl}{last_post}");
        content.blocks[first_b].spans[first_s].text = new_text;
    } else {
        // First affected span: keep the pre-match prefix plus the replacement.
        content.blocks[first_b].spans[first_s].text = format!("{first_pre}{repl}");
        // Middle spans: their text is fully inside the match range and removed.
        for &(b, s, _, _) in segs.iter().skip(first + 1).take(last - first - 1) {
            content.blocks[b].spans[s].text = String::new();
        }
        // Last affected span: keep the post-match suffix.
        content.blocks[last_b].spans[last_s].text = last_post;
    }

    // Prune spans that ended up empty (spec §4.2 rule 4); empty blocks stay.
    for block in content.blocks.iter_mut() {
        block.spans.retain(|span| !span.text.is_empty());
    }

    // Anchor offset bookkeeping (spec §4.3).
    let delta = repl.chars().count() as isize - (m.end - m.start) as isize;
    let new_len = content.char_len();
    for anchor in content.anchors.iter_mut() {
        let off = anchor.char_offset();
        let next = if off > m.end {
            off.saturating_add_signed(delta)
        } else {
            off
        };
        // Invariant: every anchor offset must stay within the new body length
        // (spec §4.3); offsets past the end are converged to `char_len()`.
        anchor.set_char_offset(next.min(new_len));
    }
    Ok(())
}

/// Apply one validated match to the mutable document.
///
/// For a shared alias the write-back lands on the resolved master entry
/// (master dangling falls back to the alias itself), matching upstream
/// `set_node_name` / master text buffer behavior.
fn apply_match(
    doc: &mut Document,
    query: &str,
    repl: &str,
    m: &SearchMatch,
    options: &SearchOptions,
) -> Result<(), SearchError> {
    let entry = resolve_effective_entry_mut(doc, m.node_id).ok_or(SearchError::MatchNotFound)?;

    match m.field {
        MatchField::NodeName => {
            entry.data.name = replace_all_in_str(&entry.data.name, query, repl, options);
        }
        MatchField::Content => {
            replace_in_content(&mut entry.content, m, repl)?;
        }
        MatchField::CodeBoxText => {
            let MatchLocation::Anchor { anchor_index, .. } = m.location else {
                return Err(SearchError::MatchNotFound);
            };
            let anchor = entry
                .content
                .anchors
                .get_mut(anchor_index)
                .ok_or(SearchError::AnchorIndexOutOfRange(anchor_index))?;
            match anchor {
                ct_core::AnchoredObject::CodeBox(codebox) => {
                    codebox.text = replace_all_in_str(&codebox.text, query, repl, options);
                }
                _ => return Err(SearchError::MatchNotFound),
            }
        }
        MatchField::LinkTarget => {
            let MatchLocation::Content { block, span, .. } = m.location else {
                return Err(SearchError::MatchNotFound);
            };
            let raw = entry
                .content
                .blocks
                .get(block)
                .and_then(|b| b.spans.get(span))
                .and_then(|s| s.style.link.as_deref())
                .ok_or(SearchError::MatchNotFound)?;
            let new_raw = replace_link_raw(raw, query, repl, options, MatchField::LinkTarget)?;
            let Some(span_mut) = entry
                .content
                .blocks
                .get_mut(block)
                .and_then(|b| b.spans.get_mut(span))
            else {
                return Err(SearchError::MatchNotFound);
            };
            span_mut.style.link = Some(new_raw);
        }
        MatchField::ImagePngLinkTarget => {
            let MatchLocation::Anchor { anchor_index, .. } = m.location else {
                return Err(SearchError::MatchNotFound);
            };
            let anchor = entry
                .content
                .anchors
                .get_mut(anchor_index)
                .ok_or(SearchError::AnchorIndexOutOfRange(anchor_index))?;
            match anchor {
                ct_core::AnchoredObject::ImagePng(image) => {
                    let new_raw = replace_link_raw(
                        &image.link,
                        query,
                        repl,
                        options,
                        MatchField::ImagePngLinkTarget,
                    )?;
                    image.link = new_raw;
                }
                _ => return Err(SearchError::MatchNotFound),
            }
        }
        // Tags / TableRawText / EmbeddedFileName / ImageAnchorName are find-only.
        other => return Err(SearchError::ReplaceUnsupported(other)),
    }
    Ok(())
}

/// Replace a single match previously returned by [`crate::find_matches`].
///
/// The match is applied against the current document state; stale offsets that
/// no longer resolve return [`SearchError::MatchNotFound`].
pub fn replace_one(
    document: &mut Document,
    query: &str,
    replacement: &str,
    search_match: &SearchMatch,
    options: &SearchOptions,
) -> Result<ReplaceReport, SearchError> {
    if query.is_empty() {
        return Err(SearchError::EmptyQuery);
    }
    let Some(entry) = document.node(search_match.node_id) else {
        return Err(SearchError::MatchNotFound);
    };
    let effective = resolve_effective_entry(document, entry);
    if effective.data.is_readonly {
        return Err(SearchError::NodeReadOnly(search_match.node_id));
    }
    if !field_is_replaceable(search_match.field) {
        return Err(SearchError::ReplaceUnsupported(search_match.field));
    }
    if matches!(
        search_match.field,
        MatchField::LinkTarget | MatchField::ImagePngLinkTarget
    ) && !link_targets_enabled(options)
    {
        return Err(SearchError::ReplaceUnsupported(search_match.field));
    }

    apply_match(document, query, replacement, search_match, options)?;
    Ok(ReplaceReport {
        replaced: 1,
        skipped_readonly: 0,
        skipped_unsupported: 0,
    })
}

/// Replace every match of `query` in the document.
///
/// All matches are located first against a consistent snapshot, then applied
/// in reverse preorder / reverse offset order so earlier offsets stay valid
/// (spec §4.4). Read-only nodes and v1-unsupported fields are counted as
/// skipped, not fatal errors.
pub fn replace_all(
    document: &mut Document,
    query: &str,
    replacement: &str,
    options: &SearchOptions,
) -> Result<ReplaceReport, SearchError> {
    if query.is_empty() {
        return Err(SearchError::EmptyQuery);
    }
    let matches = crate::find_matches(document, query, options)?;
    let mut report = ReplaceReport::default();

    for m in matches.iter().rev() {
        if let Some(entry) = document.node(m.node_id) {
            let effective = resolve_effective_entry(document, entry);
            if effective.data.is_readonly {
                report.skipped_readonly += 1;
                continue;
            }
            if !field_is_replaceable(m.field) {
                report.skipped_unsupported += 1;
                continue;
            }
            if matches!(
                m.field,
                MatchField::LinkTarget | MatchField::ImagePngLinkTarget
            ) && !link_targets_enabled(options)
            {
                report.skipped_unsupported += 1;
                continue;
            }
        } else {
            continue;
        }

        match apply_match(document, query, replacement, m, options) {
            Ok(()) => report.replaced += 1,
            Err(SearchError::MatchNotFound) => {
                // Stale after an earlier replacement: internal skip, not fatal.
            }
            Err(SearchError::ReplaceUnsupported(_)) => report.skipped_unsupported += 1,
            Err(SearchError::NodeReadOnly(_)) => report.skipped_readonly += 1,
            Err(other) => return Err(other),
        }
    }
    Ok(report)
}

//! Literal substring matching over the document model (spec §3).

use std::collections::HashSet;

use ct_core::{Document, NodeContent, NodeData, NodeEntry, NodeId};
use thiserror::Error;

use crate::options::SearchOptions;

/// Which searchable upstream field produced a match.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MatchField {
    /// Node title (`NodeData.name`).
    NodeName,
    /// Node tags string (`NodeData.tags`).
    Tags,
    /// Visible body text (`NodeContent` blocks/spans plain text).
    Content,
    /// Code box body text (`AnchoredObject::CodeBox.text`).
    CodeBoxText,
    /// Raw table XML payload (`AnchoredObject::Table.text`); find-only in v1.
    TableRawText,
    /// Target of a persistent link stored in `SpanStyle.link`.
    LinkTarget,
    /// Target of an image PNG link (`ImagePng.link`).
    ImagePngLinkTarget,
    /// Embedded file name (`EmbeddedFile.file_name`); find-only in v1.
    EmbeddedFileName,
    /// Header anchor name (`ImageAnchor.anchor_name`); find-only in v1.
    ImageAnchorName,
}

/// Where a match lives inside the node.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MatchLocation {
    /// Metadata field (NodeName / Tags): no block/span coordinates.
    Metadata,
    /// Body text match: block index, span index inside the block, scalar
    /// offset inside that span's text.
    Content {
        /// Block index into `NodeContent.blocks`.
        block: usize,
        /// Span index inside the block.
        span: usize,
        /// Scalar offset inside that span's text.
        span_start: usize,
    },
    /// Anchored object match: index into `NodeContent.anchors`, plus optional
    /// table cell index (v1: always `None`, cell access deferred).
    Anchor {
        /// Index into `NodeContent.anchors`.
        anchor_index: usize,
        /// Reserved for cell-level table access; always `None` in v1.
        cell_idx: Option<usize>,
    },
}

/// One match produced by [`find_matches`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchMatch {
    /// Owning node id (resolved shared-master node keeps its own id).
    pub node_id: NodeId,
    /// Which field matched.
    pub field: MatchField,
    /// Scalar start offset within that field's text.
    pub start: usize,
    /// Scalar end offset (exclusive) within that field's text.
    pub end: usize,
    /// The matched substring, exactly as stored in the source field.
    pub matched_text: String,
    /// Match coordinates inside the node.
    pub location: MatchLocation,
    /// 1-based line number in the node body plain text (upstream `line_num`);
    /// `None` for metadata / anchored-object matches.
    pub line: Option<u32>,
}

/// Errors returned by search / replacement entry points (spec §2.6).
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum SearchError {
    /// Empty search query (upstream disables OK on empty entry,
    /// `ct_dialogs_find.cc:137`).
    #[error("empty search query")]
    EmptyQuery,

    /// `scope_root` does not exist in the document.
    #[error("scope root node not found: {0:?}")]
    InvalidScopeRoot(NodeId),

    /// The match passed to `replace_one` no longer resolves in the document.
    #[error("match not found in the current document")]
    MatchNotFound,

    /// Regular-expression mode is not supported in v1 (see spec §5).
    #[error("regular expression mode is not supported in v1")]
    RegexUnsupported,

    /// A deferred upstream option was supplied to a v1 entry point.
    #[error("deferred search option '{0}' is not supported in v1")]
    DeferredOption(&'static str),

    /// The target field cannot be replaced in v1 (see spec §4.1).
    #[error("replace is not supported for field {0:?}")]
    ReplaceUnsupported(MatchField),

    /// The node is read-only and must not be mutated.
    #[error("node is read-only: {0:?}")]
    NodeReadOnly(NodeId),

    /// The referenced anchored object index is out of range.
    #[error("anchored object index out of range: {0}")]
    AnchorIndexOutOfRange(usize),
}

/// One literal hit inside a field's text, scalar offsets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct RawMatch {
    start: usize,
    end: usize,
}

/// Dedup key for a search match.
type MatchKey = (NodeId, MatchField, MatchLocation, usize, usize, String);

/// Whether `c` counts as a word character for the v1 boundary approximation.
fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Case-insensitive character equality per spec §3.4.
fn chars_equal(a: char, b: char, case_sensitive: bool) -> bool {
    if case_sensitive {
        a == b
    } else {
        a.to_lowercase().eq(b.to_lowercase())
    }
}

/// Non-overlapping literal substring scan over one field text.
///
/// Offsets are Unicode scalar counts; the query is treated as an ordinary
/// literal (no regex interpretation), matching spec §3.4.
fn scan_literal(text: &str, query: &str, options: &SearchOptions) -> Vec<RawMatch> {
    scan_public(text, query, options)
        .into_iter()
        .map(|(start, end)| RawMatch { start, end })
        .collect()
}

/// Crate-internal scan helper exposed for the replacement layer; returns
/// non-overlapping `(start, end)` scalar ranges.
pub(crate) fn scan_public(text: &str, query: &str, options: &SearchOptions) -> Vec<(usize, usize)> {
    let mut out: Vec<(usize, usize)> = Vec::new();
    let query_chars: Vec<char> = query.chars().collect();
    let qlen = query_chars.len();
    if qlen == 0 {
        return out;
    }
    let text_chars: Vec<char> = text.chars().collect();
    let n = text_chars.len();
    let case_sensitive = options.match_case;

    let mut i = 0usize;
    while i + qlen <= n {
        let mut hit = true;
        for (k, qc) in query_chars.iter().enumerate() {
            if !chars_equal(text_chars[i + k], *qc, case_sensitive) {
                hit = false;
                break;
            }
        }
        if hit {
            let left_boundary = i == 0 || !is_word_char(text_chars[i - 1]);
            let right_boundary = i + qlen == n || !is_word_char(text_chars[i + qlen]);
            let left_ok = !options.start_word && !options.whole_word || left_boundary;
            let right_ok = !options.whole_word || right_boundary;
            if left_ok && right_ok {
                out.push((i, i + qlen));
                // Non-overlapping: continue after the match ends.
                i += qlen;
                continue;
            }
        }
        i += 1;
    }
    out
}

/// Minimal standard-alphabet base64 decoder returning the decoded text lossy.
///
/// v1 does not depend on the `base64` crate from this crate; File/Fold link
/// targets store a base64 path, so the searchable target is the decoded path
/// (spec §3.3). Malformed payloads decode to an empty string.
fn decode_base64_lossy(input: &str) -> String {
    let value = |c: u8| -> Option<u8> {
        match c {
            b'A'..=b'Z' => Some(c - b'A'),
            b'a'..=b'z' => Some(c - b'a' + 26),
            b'0'..=b'9' => Some(c - b'0' + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    };
    let mut out = Vec::new();
    let mut acc = 0u32;
    let mut bits = 0u32;
    for ch in input.bytes().filter_map(value) {
        acc = (acc << 6) | u32::from(ch);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((acc >> bits) & 0xFF) as u8);
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Searchable text for a raw link property value.
///
/// File/Fold targets are stored as base64 and searched as their decoded path;
/// Webs/Node/Unknown values keep the raw string.
fn searchable_link_text(raw: &str) -> String {
    if let Some(tail) = raw
        .strip_prefix("file ")
        .or_else(|| raw.strip_prefix("fold "))
    {
        decode_base64_lossy(tail)
    } else {
        raw.to_owned()
    }
}

/// Resolve the effective entry for a shared alias: a shared node points at
/// its master entry; a dangling master falls back to the entry itself
/// (spec §3.1, `core-model.md` §7.5).
///
/// Shared by the exclusion-bitfield walk, readonly judgment and the
/// replacement write-back target, aligning with upstream
/// `ct_treestore.cc` master resolution.
pub(crate) fn resolve_effective_entry<'a>(
    doc: &'a Document,
    entry: &'a NodeEntry,
) -> &'a NodeEntry {
    if let Some(master) = entry.shared_master_id
        && let Some(master_entry) = doc.node(master)
    {
        return master_entry;
    }
    entry
}

/// Resolve the visible metadata / content of a shared node from its master
/// entry when the master exists; fall back to the entry itself otherwise.
fn resolve_visible<'a>(doc: &'a Document, entry: &'a NodeEntry) -> (&'a NodeData, &'a NodeContent) {
    let effective = resolve_effective_entry(doc, entry);
    (&effective.data, &effective.content)
}

/// Map a plain-text scalar offset to `(block, span, span_start)`.
///
/// Defensive default for an empty block list (OBS-1): a Content match
/// presupposes non-empty plain text, but an empty document must not index
/// `blocks[0]`.
fn locate_offset(content: &NodeContent, offset: usize) -> MatchLocation {
    let mut acc = 0usize;
    for (block_idx, block) in content.blocks.iter().enumerate() {
        for (span_idx, span) in block.spans.iter().enumerate() {
            let len = span.text.chars().count();
            if offset < acc + len {
                return MatchLocation::Content {
                    block: block_idx,
                    span: span_idx,
                    span_start: offset - acc,
                };
            }
            acc += len;
        }
    }
    // Offset equals the end of the text: anchor it to the last span.
    let Some(last_block) = content.blocks.last() else {
        return MatchLocation::Content {
            block: 0,
            span: 0,
            span_start: 0,
        };
    };
    let last_span = last_block.spans.len().saturating_sub(1);
    MatchLocation::Content {
        block: content.blocks.len().saturating_sub(1),
        span: last_span,
        span_start: last_block.spans[last_span].text.chars().count(),
    }
}

/// 1-based body line number containing the scalar offset.
fn line_number(plain: &str, offset: usize) -> u32 {
    let prefix: String = plain.chars().take(offset).collect();
    u32::try_from(prefix.chars().filter(|c| *c == '\n').count())
        .unwrap_or(u32::MAX)
        .saturating_add(1)
}

/// Collect matches for one node on its visible (master-resolved) text.
fn collect_node(
    doc: &Document,
    node_id: NodeId,
    entry: &NodeEntry,
    query: &str,
    options: &SearchOptions,
    sink: &mut dyn FnMut(SearchMatch),
) {
    let (data, content) = resolve_visible(doc, entry);

    // 1. Body plain text, span links and anchored objects are all gated by
    // `match_content` (upstream `node_content` flow, ct_actions_find.cc:427).
    if options.match_content {
        let plain = content.plain_text();
        for m in scan_literal(&plain, query, options) {
            let matched_text: String = plain.chars().take(m.end).collect::<Vec<_>>()
                [m.start..m.end]
                .iter()
                .collect();
            sink(SearchMatch {
                node_id,
                field: MatchField::Content,
                start: m.start,
                end: m.end,
                matched_text,
                location: locate_offset(content, m.start),
                line: Some(line_number(&plain, m.start)),
            });
        }

        // 2. Persistent span link targets (raw property value, spec §3.3).
        for (block_idx, block) in content.blocks.iter().enumerate() {
            for (span_idx, span) in block.spans.iter().enumerate() {
                let Some(raw) = span.style.link.as_deref() else {
                    continue;
                };
                let searchable = searchable_link_text(raw);
                for m in scan_literal(&searchable, query, options) {
                    let matched_text: String = searchable.chars().collect::<Vec<_>>()
                        [m.start..m.end]
                        .iter()
                        .collect();
                    sink(SearchMatch {
                        node_id,
                        field: MatchField::LinkTarget,
                        start: m.start,
                        end: m.end,
                        matched_text,
                        location: MatchLocation::Content {
                            block: block_idx,
                            span: span_idx,
                            span_start: m.start,
                        },
                        line: None,
                    });
                }
            }
        }

        // 3. Anchored objects, in stored anchor order.
        for (anchor_index, anchor) in content.anchors.iter().enumerate() {
            match anchor {
                ct_core::AnchoredObject::CodeBox(codebox) => {
                    scan_field(
                        node_id,
                        MatchField::CodeBoxText,
                        &codebox.text,
                        anchor_index,
                        query,
                        options,
                        sink,
                    );
                }
                ct_core::AnchoredObject::TableHeavy(table)
                | ct_core::AnchoredObject::TableLight(table) => {
                    scan_field(
                        node_id,
                        MatchField::TableRawText,
                        &table.text,
                        anchor_index,
                        query,
                        options,
                        sink,
                    );
                }
                ct_core::AnchoredObject::ImagePng(image) => {
                    let searchable = searchable_link_text(&image.link);
                    scan_field(
                        node_id,
                        MatchField::ImagePngLinkTarget,
                        &searchable,
                        anchor_index,
                        query,
                        options,
                        sink,
                    );
                }
                ct_core::AnchoredObject::ImageEmbFile(file) => {
                    scan_field(
                        node_id,
                        MatchField::EmbeddedFileName,
                        &file.file_name,
                        anchor_index,
                        query,
                        options,
                        sink,
                    );
                }
                ct_core::AnchoredObject::ImageAnchor(anchor_name) => {
                    scan_field(
                        node_id,
                        MatchField::ImageAnchorName,
                        &anchor_name.anchor_name,
                        anchor_index,
                        query,
                        options,
                        sink,
                    );
                }
                // ImageLatex falls into the upstream `default` branch and is not
                // searched (spec §3.3). The transient Link anchor view holds no
                // persisted payload; persistent links are scanned above as spans.
                ct_core::AnchoredObject::ImageLatex(_) | ct_core::AnchoredObject::Link(_) => {}
            }
        }
    }

    // 4. Metadata: name, then tags (spec §3.5).
    if options.match_name {
        for m in scan_literal(&data.name, query, options) {
            let matched_text: String = data.name.chars().collect::<Vec<_>>()[m.start..m.end]
                .iter()
                .collect();
            sink(SearchMatch {
                node_id,
                field: MatchField::NodeName,
                start: m.start,
                end: m.end,
                matched_text,
                location: MatchLocation::Metadata,
                line: None,
            });
        }
    }
    if options.match_tags {
        for m in scan_literal(&data.tags, query, options) {
            let matched_text: String = data.tags.chars().collect::<Vec<_>>()[m.start..m.end]
                .iter()
                .collect();
            sink(SearchMatch {
                node_id,
                field: MatchField::Tags,
                start: m.start,
                end: m.end,
                matched_text,
                location: MatchLocation::Metadata,
                line: None,
            });
        }
    }
}

/// Scan one anchored-object field and push matches through the sink.
fn scan_field(
    node_id: NodeId,
    field: MatchField,
    text: &str,
    anchor_index: usize,
    query: &str,
    options: &SearchOptions,
    sink: &mut dyn FnMut(SearchMatch),
) {
    for m in scan_literal(text, query, options) {
        let matched_text: String = text.chars().collect::<Vec<_>>()[m.start..m.end]
            .iter()
            .collect();
        sink(SearchMatch {
            node_id,
            field,
            start: m.start,
            end: m.end,
            matched_text,
            location: MatchLocation::Anchor {
                anchor_index,
                cell_idx: None,
            },
            line: None,
        });
    }
}

/// Recursive preorder walk applying scope-root and exclusion bitfields.
///
/// Exclusion flags resolve to the master entry for shared aliases (MAJOR-1).
fn walk(
    doc: &Document,
    node_id: NodeId,
    parent_excluded: bool,
    options: &SearchOptions,
    query: &str,
    sink: &mut dyn FnMut(SearchMatch),
) {
    if parent_excluded {
        return;
    }
    let Some(entry) = doc.node(node_id) else {
        return;
    };
    let effective = resolve_effective_entry(doc, entry);
    if !options.override_exclusions && effective.data.exclude_me_from_search {
        return;
    }
    collect_node(doc, node_id, entry, query, options, sink);

    let children_excluded =
        !options.override_exclusions && effective.data.exclude_children_from_search;
    if let Ok(children) = doc.tree.children_of(node_id) {
        for &child in children {
            walk(doc, child, children_excluded, options, query, sink);
        }
    }
}

/// Shared search driver: runs the preorder walk and feeds matches to `sink`.
fn run(
    document: &Document,
    query: &str,
    options: &SearchOptions,
    sink: &mut dyn FnMut(SearchMatch),
) -> Result<(), SearchError> {
    if query.is_empty() {
        return Err(SearchError::EmptyQuery);
    }

    let scope: Option<NodeId> = match options.scope_root {
        Some(root) => {
            if !document.tree.contains(root) {
                return Err(SearchError::InvalidScopeRoot(root));
            }
            Some(root)
        }
        None => None,
    };

    // Dedup by (node, field, location, start, end); the match list itself is
    // not materialized on the count path (spec §2.4).
    let mut seen: HashSet<MatchKey> = HashSet::new();
    let mut dedup = |m: SearchMatch, seen: &mut HashSet<MatchKey>| {
        let key = (
            m.node_id,
            m.field,
            m.location,
            m.start,
            m.end,
            m.matched_text.clone(),
        );
        if seen.insert(key) {
            sink(m);
        }
    };

    match scope {
        Some(scope_root) => {
            // `walk` recurses the subtree itself; seed the scope root once.
            walk(document, scope_root, false, options, query, &mut |m| {
                dedup(m, &mut seen)
            });
        }
        None => {
            let root_children = document.tree.children_of(NodeId::ROOT).unwrap_or(&[]);
            for &child in root_children {
                walk(document, child, false, options, query, &mut |m| {
                    dedup(m, &mut seen)
                });
            }
        }
    }
    Ok(())
}

/// Find all matches of `query` in `document` per `options`.
///
/// Matches are returned in document preorder; within a node, body text
/// matches precede metadata matches (spec §3.5). The list is deduplicated: a
/// given `(node, field, location, range)` appears at most once.
pub fn find_matches(
    document: &Document,
    query: &str,
    options: &SearchOptions,
) -> Result<Vec<SearchMatch>, SearchError> {
    let mut out = Vec::new();
    run(document, query, options, &mut |m| out.push(m))?;
    Ok(out)
}

/// Number of matches, equivalent to `find_matches(...).map(|m| m.len())`,
/// implemented without materializing the full list.
pub fn count_matches(
    document: &Document,
    query: &str,
    options: &SearchOptions,
) -> Result<usize, SearchError> {
    let mut count = 0usize;
    run(document, query, options, &mut |_| count += 1)?;
    Ok(count)
}

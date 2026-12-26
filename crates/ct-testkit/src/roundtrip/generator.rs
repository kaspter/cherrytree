//! Deterministic hand-written SplitMix64 generator for roundtrip property cases.
//!
//! No external randomness crate is used (A0 R3 decision, spec §8.3): the PRNG
//! is a fixed SplitMix64 (`generator` id `splitmix64-v1`), case seeds are
//! derived from the CLI root seed and the 0-based case index, and every value
//! inside a case consumes the PRNG stream in a fixed order. The same seed,
//! case count and code baseline reproduce the same case sequence and verdict.
//!
//! The generated documents satisfy the `core-model.md` invariants listed in
//! spec §5.1: positive unique ids, reachable shared masters, in-range anchor
//! offsets, valid table snippets, persisted anchors only, no illegal C0
//! control characters, and no KD-05/06 non-expressible semantics.

use ct_core::{
    AnchorExpandedState, AnchoredObject, Block, Bookmark, CodeBox, Document, EmbeddedFile,
    FontFamily, ImageAnchor, ImageLatex, ImagePng, Justification, NodeContent, NodeData, NodeEntry,
    NodeId, PLAIN_TEXT_SYNTAX, RICH_TEXT_SYNTAX, SpanStyle, StorageKind, Table, TextScale,
    TextSpan, Weight,
};

/// PRNG algorithm identifier frozen by spec §5.2.1.
pub const GENERATOR_ID: &str = "splitmix64-v1";

/// SplitMix64 golden-ratio constant.
const GOLDEN: u64 = 0x9E37_79B9_7F4A_7C15;
const MIX_A: u64 = 0xBF58_476D_1CE4_E5B9;
const MIX_B: u64 = 0x94D0_49BB_1331_11EB;

/// Target storage format for one generated case.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoundtripFormat {
    /// SQLite single-file `.ctb`.
    Ctb,
    /// XML single-file `.ctd`.
    Ctd,
    /// Encrypted container `.ctx` (inner `.ctb`).
    Ctx,
    /// Encrypted container `.ctz` (inner `.ctd`).
    Ctz,
    /// Directory-based multifile storage.
    Multifile,
}

/// Transitional source provenance for the counted property loop: the ctx inner
/// is a legacy `.ctb`, so it tags `Ctb` to keep the ctb writer in its legacy
/// offset-preserving mode (F-02, spec §6.2).
fn legacy_source_kind(target: RoundtripFormat) -> Option<StorageKind> {
    match target {
        RoundtripFormat::Ctb => Some(StorageKind::Ctb),
        RoundtripFormat::Ctd => Some(StorageKind::Ctd),
        RoundtripFormat::Ctx => Some(StorageKind::Ctb),
        RoundtripFormat::Ctz => Some(StorageKind::Ctz),
        RoundtripFormat::Multifile => Some(StorageKind::MultiFile),
    }
}

impl RoundtripFormat {
    /// Canonical report token matching `StorageKind::as_str`.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ctb => "ctb",
            Self::Ctd => "ctd",
            Self::Ctx => "ctx",
            Self::Ctz => "ctz",
            Self::Multifile => "multifile",
        }
    }

    /// File extension used for the temporary roundtrip path.
    #[must_use]
    pub fn extension(self) -> &'static str {
        match self {
            Self::Ctb => "ctb",
            Self::Ctd => "ctd",
            Self::Ctx => "ctx",
            Self::Ctz => "ctz",
            Self::Multifile => "dir",
        }
    }

    /// Inner storage kind this format's reader stamps on the loaded model.
    #[must_use]
    pub fn inner_storage_kind(self) -> Option<StorageKind> {
        match self {
            Self::Ctb => Some(StorageKind::Ctb),
            Self::Ctd => Some(StorageKind::Ctd),
            Self::Ctx => Some(StorageKind::Ctx),
            Self::Ctz => Some(StorageKind::Ctz),
            Self::Multifile => Some(StorageKind::MultiFile),
        }
    }

    /// Rotation order used by the property loop (spec G10).
    pub const ROTATION: [Self; 5] = [Self::Ctb, Self::Ctd, Self::Ctx, Self::Ctz, Self::Multifile];
}

/// Accumulated coverage counters for the whole property run (spec §5.2.2).
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct Coverage {
    /// Nodes across all cases (excluding the implicit root).
    pub nodes_total: usize,
    /// Anchored objects across all cases.
    pub anchors_total: usize,
    /// Shared entries (`master_id` non-empty).
    pub shared_count: usize,
    /// `ImagePng` anchors.
    pub images_png: usize,
    /// `ImageAnchor` anchors.
    pub images_anchor: usize,
    /// `ImageLatex` anchors.
    pub images_latex: usize,
    /// `ImageEmbFile` anchors.
    pub images_embfile: usize,
    /// Rich-text spans.
    pub rich_text_span_count: usize,
    /// Heavy/light tables.
    pub tables: usize,
    /// Code boxes.
    pub codeboxes: usize,
    /// Embedded file anchors.
    pub embedded_files: usize,
    /// Bookmark entries.
    pub bookmarks: usize,
    /// Cases containing non-ASCII text.
    pub unicode_cases: usize,
    /// Empty documents (zero nodes, zero bookmarks).
    pub empty_docs: usize,
}

/// Fixed SplitMix64 state.
pub struct SplitMix64(u64);

impl SplitMix64 {
    /// Seed the PRNG.
    #[allow(dead_code)]
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    /// Next raw `u64` from the stream.
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(GOLDEN);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(MIX_A);
        z = (z ^ (z >> 27)).wrapping_mul(MIX_B);
        z ^ (z >> 31)
    }

    /// Uniform integer in `[0, bound)`; `bound == 0` returns 0.
    pub fn next_below(&mut self, bound: u64) -> u64 {
        if bound == 0 {
            return 0;
        }
        self.next_u64() % bound
    }

    /// Uniform `bool`.
    pub fn next_bool(&mut self) -> bool {
        self.next_u64() & 1 == 1
    }

    /// Pick one element by index.
    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        let index = usize::try_from(self.next_below(items.len() as u64)).unwrap_or(0);
        &items[index]
    }
}

/// Derive the per-case PRNG state from the root seed and case index.
///
/// One SplitMix64 warm-up step mixes the root seed with the case number
/// (spec §5.2.1: "SplitMix64 一次暖机 + case 序号混合").
fn case_rng(seed: u64, case: usize) -> SplitMix64 {
    let mixed = seed
        .wrapping_add(u64::try_from(case).unwrap_or(0).wrapping_mul(GOLDEN))
        .wrapping_mul(GOLDEN);
    let mut state = mixed;
    state = (state ^ (state >> 30)).wrapping_mul(MIX_A);
    state = (state ^ (state >> 27)).wrapping_mul(MIX_B);
    state ^= state >> 31;
    SplitMix64(state)
}

const ASCII_WORDS: [&str; 10] = [
    "alpha", "beta", "gamma", "node", "text", "plain", "rich", "data", "tree", "root",
];
const UNICODE_CHUNKS: [&str; 5] = ["йцу", "中文", "日本語", "😀", "🚀"];
const SPECIAL_CHARS: [char; 6] = ['&', '<', '>', '"', '\'', ';'];

/// A generated property case.
pub struct GeneratedCase {
    /// The in-memory document.
    pub document: Document,
    /// Target roundtrip format.
    pub target: RoundtripFormat,
    /// Per-case coverage deltas.
    pub coverage: Coverage,
}

/// Maximum node count, anchor count, nesting depth and text length (spec §5.2.1
/// scale upper bounds; OBS-5).
const MAX_NODES: usize = 6;
const MAX_ANCHORS_PER_NODE: usize = 2;
const MAX_DEPTH: usize = 4;
const MAX_TEXT_CHARS: usize = 32;

/// Generate one deterministic property case.
pub fn generate_case(seed: u64, case: usize) -> GeneratedCase {
    let mut rng = case_rng(seed, case);
    let mut document = Document::new();
    let mut coverage = Coverage::default();

    // G11: the counted property loop keeps source provenance aligned with the
    // target inner format so the transitional write/read paths stay symmetric;
    // cross-source combinations are exercised by the dedicated F-02 probe
    // tests (spec §6.2) and their current behavior is recorded in the report.
    let target = RoundtripFormat::ROTATION[case % RoundtripFormat::ROTATION.len()];
    document.storage_kind = legacy_source_kind(target);

    let node_count = rng.next_below((MAX_NODES + 1) as u64) as usize;
    if node_count == 0 {
        coverage.empty_docs = 1;
        return GeneratedCase {
            document,
            target,
            coverage,
        };
    }

    // Build a shallow tree: each new node attaches to root or to an existing
    // ancestor, bounded by `MAX_DEPTH`.
    let mut parent_ids: Vec<NodeId> = Vec::new();
    let mut shared_master: Option<NodeId> = None;
    let mut node_ids: Vec<NodeId> = Vec::new();

    for index in 0..node_count {
        let parent = if parent_ids.is_empty() || rng.next_bool() {
            NodeId::ROOT
        } else {
            *rng.pick(&parent_ids)
        };
        // Rich IR roundtrips through the structured ctd/ctz/multifile readers;
        // the transitional ctb reader and the ctx inner ctb keep the placeholder
        // block, so those targets stay plain-text (F-01 boundary, spec §6.1).
        let structured = matches!(
            target,
            RoundtripFormat::Ctd | RoundtripFormat::Ctz | RoundtripFormat::Multifile
        );
        let is_rich = structured && rng.next_below(2) == 0;
        let data = make_node_data(&mut rng, index, is_rich);
        let content = make_content(&mut rng, is_rich, structured, &mut coverage);
        let id = document
            .tree
            .create_node(parent, data, content)
            .expect("create generated node");
        node_ids.push(id);
        coverage.nodes_total += 1;

        // G7: occasionally turn an earlier node into a shared master and append
        // a shared clone referencing it (forward/backward ref, chain kept one
        // level deep to avoid cycles).
        if index >= 1 && shared_master.is_none() && rng.next_below(3) == 0 {
            let master = *rng.pick(&node_ids[..index]);
            shared_master = Some(master);
            let clone_parent = if parent_ids.is_empty() {
                NodeId::ROOT
            } else {
                *rng.pick(&parent_ids)
            };
            let clone_id = document.tree.next_node_id();
            let clone_entry = NodeEntry {
                data: NodeData::default(),
                content: NodeContent::default(),
                shared_master_id: Some(master),
            };
            document
                .tree
                .append_child(clone_parent, clone_id, clone_entry)
                .expect("append shared clone");
            coverage.shared_count += 1;
            node_ids.push(clone_id);
            coverage.nodes_total += 1;
        }

        let depth = depth_of(&document, id);
        if depth < MAX_DEPTH {
            parent_ids.push(id);
        }
    }

    // G8: bookmarks to existing nodes, de-duplicated by node id (the bookmark
    // table carries a UNIQUE constraint on node_id).
    let bookmark_count = rng.next_below(3) as usize;
    let mut used_bookmarks: Vec<NodeId> = Vec::new();
    for _ in 0..bookmark_count {
        if node_ids.is_empty() {
            break;
        }
        let node_id = *rng.pick(&node_ids);
        if used_bookmarks.contains(&node_id) {
            continue;
        }
        used_bookmarks.push(node_id);
        document
            .bookmarks
            .push(Bookmark::new(node_id, used_bookmarks.len() as i64));
        coverage.bookmarks += 1;
    }

    if coverage.bookmarks == 0 && node_ids.is_empty() {
        coverage.empty_docs = 1;
    }

    GeneratedCase {
        document,
        target,
        coverage,
    }
}

fn depth_of(doc: &Document, mut id: NodeId) -> usize {
    let mut depth = 0;
    while let Ok(parent) = doc.tree.parent_of(id) {
        if parent.is_root() {
            break;
        }
        id = parent;
        depth += 1;
    }
    depth
}

fn make_node_data(rng: &mut SplitMix64, index: usize, is_rich: bool) -> NodeData {
    let name = format!("node-{index}");
    let mut data = NodeData::new(name);
    data.tags = if rng.next_below(2) == 0 {
        "tag; one".to_owned()
    } else {
        String::new()
    };
    data.syntax = if is_rich {
        RICH_TEXT_SYNTAX.to_owned()
    } else {
        PLAIN_TEXT_SYNTAX.to_owned()
    };
    data
}

fn make_content(
    rng: &mut SplitMix64,
    is_rich: bool,
    structured: bool,
    coverage: &mut Coverage,
) -> NodeContent {
    let mut blocks = Vec::new();
    let mut anchors = Vec::new();

    // The transitional ctb/ctx placeholder reader keeps one unstyled span and
    // drops block justification; plain nodes on those targets keep a single
    // plain span with no justification so the projections match.
    let span_count = if structured {
        1 + rng.next_below(2) as usize
    } else {
        1
    };
    let mut block_spans: Vec<TextSpan> = Vec::new();
    for _ in 0..span_count {
        let text = make_text(rng);
        let style = if is_rich {
            make_style(rng)
        } else {
            SpanStyle::plain()
        };
        block_spans.push(TextSpan::new(text, style));
        coverage.rich_text_span_count += usize::from(is_rich);
    }
    let justification = if structured {
        match rng.next_below(4) {
            0 => None,
            1 => Some(Justification::Left),
            2 => Some(Justification::Center),
            _ => Some(Justification::Fill),
        }
    } else {
        None
    };
    blocks.push(Block::new(justification, block_spans));

    let text_len: usize = blocks
        .iter()
        .map(|block| block.plain_text().chars().count())
        .sum();

    let anchor_count = rng.next_below((MAX_ANCHORS_PER_NODE + 1) as u64) as usize;
    for _ in 0..anchor_count {
        // G9: offset 0, middle, or text_len; G6: same-offset ties.
        let offset = match rng.next_below(3) {
            0 => 0,
            1 => text_len / 2,
            _ => text_len,
        };
        let anchor = make_anchor(rng, offset, coverage);
        anchors.push(anchor);
        coverage.anchors_total += 1;
    }

    NodeContent::from_parts(blocks, anchors)
}

fn make_text(rng: &mut SplitMix64) -> String {
    let mut text = String::new();
    let word_count = 1 + rng.next_below(3) as usize;
    for i in 0..word_count {
        if i > 0 {
            text.push(' ');
        }
        match rng.next_below(4) {
            0 => text.push_str(rng.pick(&UNICODE_CHUNKS)),
            1 => {
                if rng.next_bool() {
                    text.push(SPECIAL_CHARS[rng.next_below(SPECIAL_CHARS.len() as u64) as usize]);
                    text.push(' ');
                }
                text.push_str(rng.pick(&ASCII_WORDS));
            }
            _ => text.push_str(rng.pick(&ASCII_WORDS)),
        }
    }
    if text.chars().count() > MAX_TEXT_CHARS {
        text = text.chars().take(MAX_TEXT_CHARS).collect();
    }
    text
}

fn make_style(rng: &mut SplitMix64) -> SpanStyle {
    let mut style = SpanStyle::plain();
    if rng.next_bool() {
        style.weight = Some(Weight::Heavy);
    }
    style.italic = rng.next_bool();
    style.underline = rng.next_bool();
    style.strikethrough = rng.next_bool();
    if rng.next_bool() {
        style.scale = Some(match rng.next_below(9) {
            0 => TextScale::H1,
            1 => TextScale::H2,
            2 => TextScale::H3,
            3 => TextScale::H4,
            4 => TextScale::H5,
            5 => TextScale::H6,
            6 => TextScale::Small,
            7 => TextScale::Sup,
            _ => TextScale::Sub,
        });
    }
    if rng.next_bool() {
        style.indent = Some(1 + rng.next_below(3) as u32);
    }
    if rng.next_bool() {
        style.family = Some(FontFamily::Monospace);
    }
    if rng.next_bool() {
        style.foreground = Some("#ffff00000000".to_owned());
    }
    if rng.next_bool() {
        style.background = Some("#e6e6e6e6fafa".to_owned());
    }
    style.invisible = rng.next_bool();
    if rng.next_bool() {
        style.link = Some("node 5".to_owned());
    }
    style
}

fn make_anchor(rng: &mut SplitMix64, offset: usize, coverage: &mut Coverage) -> AnchoredObject {
    let justification = match rng.next_below(3) {
        0 => Justification::Left,
        1 => Justification::Center,
        _ => Justification::Fill,
    };
    match rng.next_below(7) {
        0 => {
            coverage.codeboxes += 1;
            AnchoredObject::CodeBox(CodeBox {
                char_offset: offset,
                justification,
                text: "print(1)".to_owned(),
                syntax: "plain-text".to_owned(),
                width: 100,
                height: 50,
                width_in_pixels: true,
                highlight_brackets: false,
                show_line_numbers: false,
            })
        }
        1 | 2 => {
            coverage.tables += 1;
            let light = rng.next_bool();
            // The retained snippet carries the `is_light` marker so the ctb
            // reader (which decodes the variant from the snippet) roundtrips
            // the light/heavy distinction; the ctd/ctz/multifile readers read
            // the writer element attribute instead (spec G5, N5).
            let snippet = if light {
                "<table is_light=\"1\"><row><cell>cell</cell></row></table>".to_owned()
            } else {
                "<table><row><cell>cell</cell></row></table>".to_owned()
            };
            let table = Table {
                char_offset: offset,
                justification,
                text: snippet,
                col_min: 40,
                col_max: 105,
            };
            if light {
                AnchoredObject::TableLight(table)
            } else {
                AnchoredObject::TableHeavy(table)
            }
        }
        3 => {
            coverage.images_png += 1;
            AnchoredObject::ImagePng(ImagePng {
                char_offset: offset,
                justification,
                png: vec![0x89, 0x50, 0x4E, 0x47, 0x0A, 0x01],
                link: String::new(),
            })
        }
        4 => {
            coverage.images_anchor += 1;
            AnchoredObject::ImageAnchor(ImageAnchor {
                char_offset: offset,
                justification,
                anchor_name: "hdr".to_owned(),
                state: match rng.next_below(3) {
                    0 => AnchorExpandedState::Collapsed,
                    1 => AnchorExpandedState::Expanded,
                    _ => AnchorExpandedState::None,
                },
            })
        }
        5 => {
            coverage.images_latex += 1;
            AnchoredObject::ImageLatex(ImageLatex {
                char_offset: offset,
                justification,
                latex: "x^2".to_owned(),
            })
        }
        _ => {
            coverage.images_embfile += 1;
            coverage.embedded_files += 1;
            AnchoredObject::ImageEmbFile(EmbeddedFile {
                char_offset: offset,
                justification,
                file_name: "файл; a.txt".to_owned(),
                blob: b"embedded".to_vec(),
                time: 0,
            })
        }
    }
}

/// Aggregate per-case deltas into the run-wide coverage.
pub fn accumulate(acc: &mut Coverage, delta: &Coverage) {
    acc.nodes_total += delta.nodes_total;
    acc.anchors_total += delta.anchors_total;
    acc.shared_count += delta.shared_count;
    acc.images_png += delta.images_png;
    acc.images_anchor += delta.images_anchor;
    acc.images_latex += delta.images_latex;
    acc.images_embfile += delta.images_embfile;
    acc.rich_text_span_count += delta.rich_text_span_count;
    acc.tables += delta.tables;
    acc.codeboxes += delta.codeboxes;
    acc.embedded_files += delta.embedded_files;
    acc.bookmarks += delta.bookmarks;
    acc.unicode_cases += delta.unicode_cases;
    acc.empty_docs += delta.empty_docs;
}

/// Scan a generated case for non-ASCII text and tag the unicode coverage bit.
pub fn tag_unicode(case: &mut GeneratedCase) {
    let has_unicode = case.document.tree.nodes().any(|(_, entry)| {
        entry
            .content
            .blocks
            .iter()
            .any(|block| block.spans.iter().any(|span| !span.text.is_ascii()))
    });
    if has_unicode {
        case.coverage.unicode_cases = 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_seed_and_case_reproduce_the_same_document() {
        let first = generate_case(20261227, 7);
        let second = generate_case(20261227, 7);
        assert_eq!(
            first.document.tree.preorder(),
            second.document.tree.preorder()
        );
        assert_eq!(first.document.bookmarks, second.document.bookmarks);
        assert_eq!(first.document.storage_kind, second.document.storage_kind);
        assert_eq!(first.target, second.target);
    }

    #[test]
    fn different_seed_or_case_changes_the_case() {
        // The raw PRNG stream must differ across seeds and case indices, and the
        // accumulated coverage over a batch must differ when the seed moves.
        let mut a = SplitMix64::new(20261227);
        let mut b = SplitMix64::new(20261228);
        assert_ne!(a.next_u64(), b.next_u64());

        let mut ra = case_rng(20261227, 3);
        let mut rb = case_rng(20261227, 4);
        assert_ne!(ra.next_u64(), rb.next_u64());

        let batch: Coverage = (0..12)
            .map(|case| generate_case(20261227, case).coverage)
            .fold(Coverage::default(), |mut acc, cov| {
                acc.nodes_total += cov.nodes_total;
                acc.anchors_total += cov.anchors_total;
                acc.shared_count += cov.shared_count;
                acc
            });
        let batch_other: Coverage = (0..12)
            .map(|case| generate_case(20261228, case).coverage)
            .fold(Coverage::default(), |mut acc, cov| {
                acc.nodes_total += cov.nodes_total;
                acc.anchors_total += cov.anchors_total;
                acc.shared_count += cov.shared_count;
                acc
            });
        assert_ne!(batch.nodes_total, batch_other.nodes_total);
    }

    #[test]
    fn generated_documents_hold_core_invariants() {
        for case in 0..40 {
            let generated = generate_case(20261227, case);
            let doc = &generated.document;
            for (id, entry) in doc.tree.nodes() {
                assert!(id.raw() > 0, "node id must be positive");
                if let Some(master) = entry.shared_master_id {
                    assert!(doc.tree.contains(master), "shared master must exist");
                    assert_ne!(master, id, "shared self-reference is a cycle");
                }
                for anchor in &entry.content.anchors {
                    assert!(
                        anchor.is_persisted(),
                        "transient Link must not be persisted"
                    );
                    assert!(
                        anchor.char_offset() <= entry.content.char_len(),
                        "anchor offset must be in range"
                    );
                }
            }
        }
    }

    #[test]
    fn splitmix64_is_deterministic_and_well_spread() {
        let mut a = SplitMix64::new(42);
        let mut b = SplitMix64::new(42);
        let first: Vec<u64> = (0..8).map(|_| a.next_u64()).collect();
        let second: Vec<u64> = (0..8).map(|_| b.next_u64()).collect();
        assert_eq!(first, second);
        assert!(first.windows(2).all(|w| w[0] != w[1]));
    }
}

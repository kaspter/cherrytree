//! Shared importer plumbing: frozen constants, node/content assembly, link
//! normalization and internal-link backfill.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use ct_core::{
    AnchoredObject, CodeBox, Document, Justification, NodeContent, NodeData, NodeId,
    PLAIN_TEXT_SYNTAX, RICH_TEXT_SYNTAX, SpanStyle,
};

use crate::error::ImportError;
use crate::error::ImportWarning;

/// Bullet characters for unordered list levels (upstream `CHARS_LISTBUL_DEFAULT`).
pub const CHARS_LISTBUL: [&str; 6] = ["•", "◇", "▪", "-", "→", "⇒"];
/// Todo checkbox characters (upstream `CHARS_TODO_DEFAULT`).
pub const CHARS_TODO: [&str; 3] = ["☐", "☑", "☒"];
/// Horizontal rule (upstream `HORIZONTAL_RULE_DEFAULT`, 33 `~`).
pub const HRULE: &str = "~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~";
/// CodeBox frame width / height (upstream defaults).
pub const CODEBOX_WIDTH: i32 = 500;
pub const CODEBOX_HEIGHT: i32 = 100;
/// Default table column width (upstream `tableColWidthDefault`).
pub const TABLE_COL_WIDTH: i32 = 60;
/// Cell count above which a table is light (upstream `tableCellsGoLight`).
pub const TABLE_CELLS_GO_LIGHT: usize = 25;
/// Tomboy `<highlight>` background (upstream `COLOR_48_YELLOW`).
pub const COLOR_HIGHLIGHT: &str = "#bbbbbbbb0000";
/// Conservative single-file size bound (16 MiB), spec §4.6.
pub const MAX_INPUT_BYTES: u64 = 16 * 1024 * 1024;

/// Prefix marking a span whose link target is an in-tree node name, to be resolved
/// during document assembly (spec §4.5).
pub const INTERNAL_PREFIX: &str = "internal:";

/// A pending internal link span: (block index, span index, target name).
type PendingSpot = (usize, usize, String);
/// A node's pending internal links, keyed by [`NodeId`].
type PendingLink = (NodeId, Vec<PendingSpot>);

/// Node syntax kind: rich text or plain text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Syntax {
    /// Rich text (`custom-colors`).
    Rich,
    /// Plain text (`plain-text`).
    Plain,
}

impl Syntax {
    /// Upstream syntax identifier.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Rich => RICH_TEXT_SYNTAX,
            Self::Plain => PLAIN_TEXT_SYNTAX,
        }
    }
}

/// A parsed node still living outside a [`Document`]; assembled by [`assemble`].
#[derive(Debug, Clone)]
pub struct RawNode {
    /// Node title.
    pub name: String,
    /// Node syntax kind.
    pub syntax: Syntax,
    /// Already built blocks/anchors. Internal links are carried with [`INTERNAL_PREFIX`].
    pub content: NodeContent,
    /// Child nodes.
    pub children: Vec<RawNode>,
}

impl RawNode {
    /// Create an empty raw node.
    pub fn new(name: impl Into<String>, syntax: Syntax) -> Self {
        Self {
            name: name.into(),
            syntax,
            content: NodeContent::new(),
            children: Vec::new(),
        }
    }

    /// Replace the node content (builder style).
    pub fn with_content(mut self, content: NodeContent) -> Self {
        self.content = content;
        self
    }
}

/// Read a file strictly as UTF-8, stripping a leading UTF-8 BOM (spec §4.1).
///
/// Non-UTF-8 bytes are a fatal [`ImportError::Decode`]; v1 does not transcode
/// legacy encodings.
pub fn read_utf8(path: &Path) -> Result<String, ImportError> {
    let meta = fs::metadata(path).map_err(|e| ImportError::io(e, path))?;
    if meta.len() > MAX_INPUT_BYTES {
        return Err(ImportError::invalid_data(
            path,
            "input exceeds the 16 MiB size bound",
        ));
    }
    let bytes = fs::read(path).map_err(|e| ImportError::io(e, path))?;
    let start = if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        3
    } else {
        0
    };
    let text = std::str::from_utf8(&bytes[start..])
        .map_err(|_| ImportError::decode(path, "file is not valid UTF-8"))?;
    Ok(text.to_owned())
}

/// Read a file as raw bytes (binary importers such as Mempad).
pub fn read_bytes(path: &Path) -> Result<Vec<u8>, ImportError> {
    let meta = fs::metadata(path).map_err(|e| ImportError::io(e, path))?;
    if meta.len() > MAX_INPUT_BYTES {
        return Err(ImportError::invalid_data(
            path,
            "input exceeds the 16 MiB size bound",
        ));
    }
    fs::read(path).map_err(|e| ImportError::io(e, path))
}

/// Normalize a raw link target to the upstream storage property value (spec §4.5).
///
/// `http(s)://`, `ftp://`, `www.` → `webs <url>`; `file://` → `file <base64>`;
/// everything else → `webs http://<url>`.
pub fn normalize_link(raw: &str) -> String {
    let raw = raw.trim();
    if raw.starts_with("http://")
        || raw.starts_with("https://")
        || raw.starts_with("ftp://")
        || raw.starts_with("www.")
    {
        format!("webs {raw}")
    } else if let Some(rest) = raw.strip_prefix("file://") {
        format!("file {}", BASE64.encode(rest.as_bytes()))
    } else {
        format!("webs http://{raw}")
    }
}

/// Whether a local image path passes the upstream traversal/protocol guard (spec §4.6).
pub fn local_image_path_safe(src: &str) -> bool {
    let src = src.trim();
    !src.is_empty()
        && !src.contains(':')
        && !src.contains("..")
        && !src.starts_with('/')
        && !src.starts_with('\\')
        && !src.starts_with('~')
}

/// Build the default [`NodeData`] for an imported node (spec §2.6).
pub fn node_data(name: &str, syntax: Syntax) -> NodeData {
    let mut data = NodeData::new(name.to_owned());
    data.syntax = syntax.as_str().to_owned();
    data
}

/// Build a CodeBox anchored at `char_offset`, using the frozen §2.7 constants.
pub fn codebox_anchor(offset: usize, text: &str, syntax: &str) -> AnchoredObject {
    AnchoredObject::CodeBox(CodeBox {
        char_offset: offset,
        justification: Justification::Left,
        text: text.to_owned(),
        syntax: if syntax.is_empty() {
            PLAIN_TEXT_SYNTAX.to_owned()
        } else {
            syntax.to_owned()
        },
        width: CODEBOX_WIDTH,
        height: CODEBOX_HEIGHT,
        width_in_pixels: true,
        highlight_brackets: false,
        show_line_numbers: false,
    })
}

/// Attach the given roots to a fresh [`Document`], resolving internal links.
///
/// Returns the document, real node count and collected warnings. The document
/// carries no storage kind and an implicit [`NodeId::ROOT`] root.
pub fn assemble(roots: Vec<RawNode>) -> Result<(Document, usize, Vec<ImportWarning>), ImportError> {
    let mut doc = Document::new();
    let mut warnings: Vec<ImportWarning> = Vec::new();

    let mut ids: Vec<NodeId> = Vec::new();
    for root in &roots {
        attach(&mut doc, NodeId::ROOT, root, &mut ids)?;
    }

    let mut name_map: BTreeMap<String, NodeId> = BTreeMap::new();
    populate_names(&roots, &ids, &mut name_map);
    resolve_links(&mut doc, &roots, &ids, &name_map, &mut warnings);

    Ok((doc, ids.len(), warnings))
}

fn attach(
    doc: &mut Document,
    parent: NodeId,
    raw: &RawNode,
    ids: &mut Vec<NodeId>,
) -> Result<NodeId, ImportError> {
    let data = node_data(&raw.name, raw.syntax);
    let id = doc
        .create_node(parent, data, raw.content.clone())
        .map_err(|e| ImportError::invalid_data(&PathBuf::from(&raw.name), e.to_string()))?;
    ids.push(id);
    for child in &raw.children {
        attach(doc, id, child, ids)?;
    }
    Ok(id)
}

fn populate_names(roots: &[RawNode], ids: &[NodeId], map: &mut BTreeMap<String, NodeId>) {
    let mut index = 0;
    populate_walk(roots, ids, &mut index, map);
}

fn populate_walk(
    roots: &[RawNode],
    ids: &[NodeId],
    index: &mut usize,
    map: &mut BTreeMap<String, NodeId>,
) {
    for root in roots {
        let id = ids[*index];
        *index += 1;
        map.entry(root.name.clone()).or_insert(id);
        populate_walk(&root.children, ids, index, map);
    }
}

fn resolve_links(
    doc: &mut Document,
    roots: &[RawNode],
    ids: &[NodeId],
    name_map: &BTreeMap<String, NodeId>,
    warnings: &mut Vec<ImportWarning>,
) {
    let mut index = 0;
    let mut pending: Vec<PendingLink> = Vec::new();
    collect_pending(
        doc,
        roots,
        ids,
        &mut index,
        name_map,
        warnings,
        &mut pending,
    );

    for (id, mut spans) in pending {
        if let Some(entry) = doc.node_mut(id) {
            for (b, s, target) in spans.drain(..) {
                let resolved = name_map
                    .get(&target)
                    .map(|node_id| format!("node {node_id}"));
                if let Some(block) = entry.content.blocks.get_mut(b)
                    && let Some(span) = block.spans.get_mut(s)
                {
                    span.style.link = resolved;
                }
            }
        }
    }

    fn collect_pending(
        doc: &Document,
        roots: &[RawNode],
        ids: &[NodeId],
        index: &mut usize,
        name_map: &BTreeMap<String, NodeId>,
        warnings: &mut Vec<ImportWarning>,
        pending: &mut Vec<PendingLink>,
    ) {
        for root in roots {
            let id = ids[*index];
            *index += 1;
            let mut spots = Vec::new();
            if let Some(entry) = doc.node(id) {
                for (b, block) in entry.content.blocks.iter().enumerate() {
                    for (s, span) in block.spans.iter().enumerate() {
                        if let Some(link) = &span.style.link
                            && let Some(target) = link.strip_prefix(INTERNAL_PREFIX)
                        {
                            if !name_map.contains_key(target) {
                                warnings.push(
                                        ImportWarning::new(
                                            "unresolved_internal_link",
                                            format!(
                                                "internal link '{target}' does not match any imported node"
                                            ),
                                        )
                                        .in_node(root.name.clone()),
                                    );
                            }
                            spots.push((b, s, target.to_owned()));
                        }
                    }
                }
            }
            if !spots.is_empty() {
                pending.push((id, spots));
            }
            collect_pending(doc, &root.children, ids, index, name_map, warnings, pending);
        }
    }
}

/// Whether a raw node carries any content (text or anchored object).
pub fn has_content(raw: &RawNode) -> bool {
    !raw.content.blocks.is_empty()
        || !raw.content.anchors.is_empty()
        || raw.content.plain_text().chars().any(|c| !c.is_whitespace())
}

/// Recursively walk a source directory, producing raw nodes.
///
/// Each subdirectory becomes a node named by its basename; recognized files are
/// supplied by `file_node`. Empty directories are dropped, and the upstream
/// same-name join pass is applied (spec §3.1.4).
pub fn traverse_dir<F>(
    dir: &Path,
    file_node: F,
    warnings: &mut Vec<ImportWarning>,
) -> Result<Vec<RawNode>, ImportError>
where
    F: FnMut(&Path, &mut Vec<ImportWarning>) -> Option<RawNode>,
{
    walk_dir(dir, &mut { file_node }, warnings)
}

fn walk_dir<F>(
    dir: &Path,
    file_node: &mut F,
    warnings: &mut Vec<ImportWarning>,
) -> Result<Vec<RawNode>, ImportError>
where
    F: FnMut(&Path, &mut Vec<ImportWarning>) -> Option<RawNode>,
{
    let mut entries: Vec<std::fs::DirEntry> = std::fs::read_dir(dir)
        .map_err(|e| ImportError::io(e, dir))?
        .filter_map(|e| e.ok())
        .collect();
    entries.sort_by_key(|e| e.file_name());

    let mut children: Vec<RawNode> = Vec::new();
    for entry in entries {
        let path = entry.path();
        if entry
            .file_type()
            .map_err(|e| ImportError::io(e, &path))?
            .is_symlink()
        {
            warnings.push(ImportWarning::new(
                "symlink_skipped",
                format!("symlink '{path:?}' is not followed"),
            ));
            continue;
        }
        if path.is_dir() {
            let mut node = walk_dir(&path, file_node, warnings)?;
            children.append(&mut node);
        } else if let Some(node) = file_node(&path, warnings) {
            children.push(node);
        }
    }

    join_same_name(&mut children);

    let name = dir
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("Notebook")
        .to_owned();
    let mut node = RawNode::new(name, Syntax::Rich);
    node.children = children;
    if node.children.is_empty() && !has_content(&node) {
        Ok(Vec::new())
    } else {
        Ok(vec![node])
    }
}

/// Drop the top-level content-less directory wrapper produced by [`traverse_dir`],
/// mirroring upstream `_create_imported_nodes`, which attaches the wrapper's
/// children directly when the top node carries no content (ct_actions_import.cc:471-477).
pub fn unwrap_dir_wrapper(mut nodes: Vec<RawNode>) -> Vec<RawNode> {
    if nodes.len() == 1 {
        let mut node = nodes.pop().unwrap();
        // A sole wrapper that carries its own content is retained (it maps to a
        // real note); only the content-less directory shell is unwrapped, so its
        // children attach directly to the root (ct_actions_import.cc:483-489).
        if has_content(&node) {
            vec![node]
        } else {
            std::mem::take(&mut node.children)
        }
    } else {
        nodes
    }
}

/// Upstream two-pass same-name join (ct_imports.cc:196-237).
fn join_same_name(nodes: &mut Vec<RawNode>) {
    // Pass 1: a content node and an empty dir node with the same name swap children.
    for idx in 0..nodes.len() {
        if !has_content(&nodes[idx]) || !nodes[idx].children.is_empty() {
            continue;
        }
        if let Some(other) = nodes
            .iter()
            .position(|n| !has_content(n) && n.name == nodes[idx].name)
        {
            nodes[idx].children = std::mem::take(&mut nodes[other].children);
            nodes[other].name = String::new();
        }
    }
    nodes.retain(|n| !n.name.is_empty());

    // Pass 2: an empty dir node whose child has the same name takes the child content.
    for node in nodes.iter_mut() {
        if has_content(node) {
            continue;
        }
        if let Some(child) = node
            .children
            .iter()
            .position(|c| has_content(c) && c.children.is_empty() && c.name == node.name)
        {
            let child = node.children.remove(child);
            node.content = child.content;
        }
        join_same_name(&mut node.children);
    }
}

/// Small block/span accumulator shared by the rich-text importers (HTML, Markdown,
/// Zim). Consecutive spans sharing the same style are merged; newlines flush the
/// current block.
#[derive(Debug, Clone, Default)]
pub struct RichBuilder {
    blocks: Vec<ct_core::Block>,
    anchors: Vec<AnchoredObject>,
    spans: Vec<ct_core::TextSpan>,
    justification: Option<Justification>,
    at_block_start: bool,
    last_was_space: bool,
    collapsible_trailing_space: bool,
}

impl RichBuilder {
    /// Create an empty builder.
    pub fn new() -> Self {
        Self::default()
    }

    /// Append text with the given effective style.
    ///
    /// When `preserve_ws` is false, ordinary whitespace collapses to a single
    /// space (spec §4.4); when true, whitespace is kept verbatim.
    pub fn push_text(&mut self, text: &str, style: &SpanStyle, preserve_ws: bool) {
        if text.is_empty() {
            return;
        }
        let text = if preserve_ws {
            text.to_owned()
        } else {
            collapse_ws(
                text,
                self.at_block_start,
                self.last_was_space,
                &mut self.collapsible_trailing_space,
            )
        };
        if text.is_empty() {
            return;
        }
        // NBSP decodes to U+00A0 upstream but is written back as a plain space,
        // keeping its original count (spec §4.4).
        let text = text.replace('\u{a0}', " ");
        self.at_block_start = false;
        self.last_was_space = text.ends_with(' ');
        if let Some(last) = self.spans.last_mut()
            && last.style == *style
        {
            last.text.push_str(&text);
            return;
        }
        self.spans.push(ct_core::TextSpan::new(text, style.clone()));
    }

    /// Emit a newline: appended to the current span, then flushes the block.
    pub fn add_newline(&mut self) {
        if let Some(last) = self.spans.last_mut() {
            last.text.push('\n');
        }
        self.flush();
    }

    /// Set the justification carried by the current (open) block.
    pub fn set_justification(&mut self, justification: Option<Justification>) {
        self.justification = justification;
    }

    /// Flush the pending spans into a block.
    pub fn flush(&mut self) {
        if !self.spans.is_empty() {
            self.blocks.push(ct_core::Block::new(
                self.justification.take(),
                std::mem::take(&mut self.spans),
            ));
        }
        self.at_block_start = true;
        self.last_was_space = false;
        self.collapsible_trailing_space = false;
    }

    /// Add an anchored object at the current text offset.
    pub fn add_anchor(&mut self, mut anchor: AnchoredObject) {
        anchor.set_char_offset(self.plain_text_len());
        self.anchors.push(anchor);
    }

    /// Current concatenated plain text length in Unicode scalars.
    pub fn plain_text_len(&self) -> usize {
        let mut len = self
            .blocks
            .iter()
            .map(|b| b.plain_text().chars().count())
            .sum::<usize>();
        len += self
            .spans
            .iter()
            .map(|s| s.text.chars().count())
            .sum::<usize>();
        len
    }

    /// Trim a pending collapsible trailing space from the pending spans.
    pub fn trim_trailing_space(&mut self) {
        if self.collapsible_trailing_space
            && let Some(last) = self.spans.last_mut()
            && last.text.ends_with(' ')
        {
            last.text.pop();
        }
        self.at_block_start = true;
        self.last_was_space = false;
        self.collapsible_trailing_space = false;
    }

    /// Finish and return the assembled [`NodeContent`].
    pub fn finish(mut self) -> NodeContent {
        self.flush();
        // A trailing newline emitted by a closing block element is redundant as
        // the end of the node; strip it from the final span.
        if let Some(last_block) = self.blocks.last_mut() {
            if let Some(last_span) = last_block.spans.last_mut()
                && last_span.text.ends_with('\n')
            {
                last_span.text.pop();
                if last_span.text.is_empty() {
                    last_block.spans.pop();
                }
            }
            if last_block.spans.is_empty() {
                self.blocks.pop();
            }
        }
        NodeContent::from_parts(self.blocks, self.anchors)
    }
}

/// Collapse ordinary whitespace (including NBSP) runs to a single space and
/// trim leading/trailing whitespace, for degraded table cells (spec §4.4).
pub fn collapse_inline(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut at_start = true;
    let mut last_space = false;
    for ch in text.chars() {
        if ch.is_ascii_whitespace() || ch == '\u{a0}' {
            if !at_start && !last_space {
                out.push(' ');
                last_space = true;
            }
        } else {
            out.push(ch);
            at_start = false;
            last_space = false;
        }
    }
    out
}

fn collapse_ws(
    text: &str,
    at_block_start: bool,
    last_was_space: bool,
    trailing: &mut bool,
) -> String {
    *trailing = false;
    let mut out = String::with_capacity(text.len());
    let mut at_start = at_block_start;
    let mut last_space = last_was_space;
    for ch in text.chars() {
        if ch.is_ascii_whitespace() {
            if !at_start && !last_space {
                out.push(' ');
                last_space = true;
                *trailing = true;
            }
        } else {
            out.push(ch);
            at_start = false;
            last_space = false;
            *trailing = false;
        }
    }
    out
}

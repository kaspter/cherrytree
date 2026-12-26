//! Read-only `.ctd` XML loader.
//!
//! Parses upstream CherryTree single-file XML into an owned raw XML snapshot
//! and projects it into the frozen `ct-core` document model. The normative
//! schema, upstream history matrix and offset notes live in
//! `docs/rust/spec/ctd-schema.md`.

use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use ct_core::{
    AnchorExpandedState, AnchoredObject, Block, Bookmark, CodeBox, Document, EmbeddedFile,
    FontFamily, ImageAnchor, ImageLatex, ImagePng, Justification, NodeContent, NodeData, NodeEntry,
    NodeId, PLAIN_TEXT_SYNTAX, RICH_TEXT_SYNTAX, Rgb24, SpanStyle, StorageKind, Table, TextScale,
    TextSpan, Weight,
};
use quick_xml::XmlVersion;
use quick_xml::events::{BytesStart, Event};
use quick_xml::reader::Reader;
use thiserror::Error;

/// Upstream `CtConst::TAG_APP_NAME` / root element name.
pub const ROOT_ELEMENT: &str = "cherrytree";
/// Upstream `CtImageLatex::LatexSpecialFilename`.
pub const LATEX_SPECIAL_FILENAME: &str = "__ct_special.tex";
/// Upstream default codebox width (`CtConfig::codeboxWidth`).
pub const DEFAULT_CODEBOX_WIDTH: i32 = 500;
/// Upstream default codebox height (`CtConfig::codeboxHeight`).
pub const DEFAULT_CODEBOX_HEIGHT: i32 = 100;
/// Upstream default table column width (`CtConfig::tableColWidthDefault`).
pub const DEFAULT_TABLE_COL_WIDTH: i32 = 60;

/// Errors returned while reading a `.ctd` document.
#[derive(Debug, Error)]
pub enum CtdError {
    /// Filesystem read failure.
    #[error("cannot read {path}: {source}")]
    Io {
        /// Path that could not be read.
        path: PathBuf,
        /// Underlying I/O error.
        #[source]
        source: io::Error,
    },
    /// Input bytes are not valid UTF-8.
    #[error("invalid UTF-8 in XML document: {0}")]
    InvalidUtf8(String),
    /// XML is malformed or unsupported.
    #[error("invalid XML: {0}")]
    Xml(String),
    /// Root element is not `cherrytree`.
    #[error("invalid root element: expected <{ROOT_ELEMENT}>, found <{found}>")]
    InvalidRoot {
        /// Element name actually found.
        found: String,
    },
    /// Node id is missing, non-numeric, or non-positive.
    #[error("invalid node id {0}")]
    InvalidNodeId(i64),
    /// Two node elements use the same `unique_id`.
    #[error("duplicate node id {0}")]
    DuplicateNodeId(i64),
    /// Shared node references a master that is not present in the document.
    #[error("shared node {node_id} references missing master {master_id}")]
    MissingMaster {
        /// Shared node id.
        node_id: i64,
        /// Missing master id.
        master_id: i64,
    },
    /// Shared-node inheritance contains a cycle.
    #[error("shared node master cycle involving node {0}")]
    SharedMasterCycle(i64),
    /// Complete node text length is known after slot parsing; anchors must fit.
    #[error("node {node_id} anchor offset {offset} exceeds text length {text_len}")]
    InvalidAnchorOffset {
        /// Node containing the anchor.
        node_id: i64,
        /// Anchor offset from the XML slot.
        offset: usize,
        /// Plain text length in Unicode scalars.
        text_len: usize,
    },
    /// Base64 image/embedded-file payload is malformed.
    #[error("node {node_id} offset {offset} has invalid base64: {message}")]
    InvalidBase64 {
        /// Node containing the image.
        node_id: i64,
        /// Image offset used as diagnostic context.
        offset: usize,
        /// Decoder error text.
        message: String,
    },
    /// `ct-core` tree invariant failed.
    #[error(transparent)]
    Core(#[from] ct_core::CoreError),
}

/// One decoded XML attribute in document order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawXmlAttribute {
    /// Attribute name as written.
    pub name: String,
    /// Decoded and XML-1.0-normalized attribute value.
    pub value: String,
}

/// One raw XML node: element or text (including CDATA and entity expansions).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RawXmlNode {
    /// Element child.
    Element(RawXmlElement),
    /// Decoded text child.
    Text(String),
}

/// Owned XML element snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawXmlElement {
    /// Element name.
    pub name: String,
    /// Attributes in document order.
    pub attributes: Vec<RawXmlAttribute>,
    /// Child nodes.
    pub children: Vec<RawXmlNode>,
    /// Exact source slice for `<table>` elements; `None` for other elements.
    pub raw_xml: Option<String>,
}

impl RawXmlElement {
    /// First value of attribute `name`, if present.
    #[must_use]
    pub fn attr(&self, name: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|attr| attr.name == name)
            .map(|attr| attr.value.as_str())
    }

    /// Element children in document order.
    pub fn elements(&self) -> impl Iterator<Item = &RawXmlElement> {
        self.children.iter().filter_map(|child| match child {
            RawXmlNode::Element(element) => Some(element),
            RawXmlNode::Text(_) => None,
        })
    }

    /// Concatenate direct text children (decoded).
    #[must_use]
    pub fn text_content(&self) -> String {
        let mut out = String::new();
        for child in &self.children {
            if let RawXmlNode::Text(text) = child {
                out.push_str(text);
            }
        }
        out
    }
}

/// Owned snapshot of the parsed XML document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawXmlDocument {
    /// Root element (`cherrytree`).
    pub root: RawXmlElement,
}

/// Result of loading a `.ctd` document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CtdLoadResult {
    /// Projected document model.
    pub document: Document,
    /// Lossless semantic XML snapshot (decoded attributes/text + raw table XML).
    pub raw: RawXmlDocument,
}

/// Load a `.ctd` document from disk without modifying it.
pub fn load_ctd(path: impl AsRef<Path>) -> Result<CtdLoadResult, CtdError> {
    let path = path.as_ref();
    let bytes = fs::read(path).map_err(|source| CtdError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    parse_ctd_bytes(&bytes)
}

/// Parse `.ctd` bytes (UTF-8, optional UTF-8 BOM).
pub fn parse_ctd_bytes(bytes: &[u8]) -> Result<CtdLoadResult, CtdError> {
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    let source = std::str::from_utf8(bytes)
        .map_err(|err| CtdError::InvalidUtf8(format!("byte {}", err.valid_up_to())))?;
    parse_ctd_str(source)
}

/// Parse `.ctd` XML from a string.
pub fn parse_ctd_str(source: &str) -> Result<CtdLoadResult, CtdError> {
    let raw = parse_raw_xml(source)?;
    let document = project_document(&raw)?;
    Ok(CtdLoadResult { document, raw })
}

#[derive(Debug)]
struct ParserFrame {
    start: usize,
    element: RawXmlElement,
}

fn parse_raw_xml(source: &str) -> Result<RawXmlDocument, CtdError> {
    let mut reader = Reader::from_str(source);
    reader.config_mut().trim_text(false);
    let mut stack: Vec<ParserFrame> = Vec::new();
    let mut root: Option<RawXmlElement> = None;

    loop {
        let before = reader.buffer_position() as usize;
        let event = reader
            .read_event()
            .map_err(|err| CtdError::Xml(format!("at byte {before}: {err}")))?;
        let after = reader.buffer_position() as usize;
        match event {
            Event::Start(start) => {
                let element = element_from_start(&start)?;
                stack.push(ParserFrame {
                    start: before,
                    element,
                });
            }
            Event::Empty(start) => {
                let mut element = element_from_start(&start)?;
                if element.name == "table" {
                    element.raw_xml = Some(source[before..after].to_owned());
                }
                append_element(&mut stack, &mut root, element)?;
            }
            Event::End(end) => {
                let name = end.name().into_inner().to_owned();
                let mut frame = stack
                    .pop()
                    .ok_or_else(|| CtdError::Xml(format!("unexpected closing tag </{name}>")))?;
                if frame.element.name != name {
                    return Err(CtdError::Xml(format!(
                        "mismatched closing tag </{}> for <{}>",
                        name, frame.element.name
                    )));
                }
                if name == "table" {
                    frame.element.raw_xml = Some(source[frame.start..after].to_owned());
                }
                append_element(&mut stack, &mut root, frame.element)?;
            }
            Event::Text(text) => {
                let decoded = text.xml10_content();
                append_text(&mut stack, &mut root, decoded.as_ref())?;
            }
            Event::CData(data) => {
                let decoded = data.xml10_content();
                append_text(&mut stack, &mut root, decoded.as_ref())?;
            }
            Event::GeneralRef(reference) => {
                let resolved = reference
                    .resolve_char_ref()
                    .map_err(|err| CtdError::Xml(format!("at byte {before}: {err}")))?;
                if let Some(ch) = resolved {
                    append_text(&mut stack, &mut root, &ch.to_string())?;
                } else {
                    let text = match reference.as_ref() {
                        "lt" => "<",
                        "gt" => ">",
                        "amp" => "&",
                        "quot" => "\"",
                        "apos" => "'",
                        other => {
                            return Err(CtdError::Xml(format!(
                                "unsupported entity reference &{other};"
                            )));
                        }
                    };
                    append_text(&mut stack, &mut root, text)?;
                }
            }
            Event::Decl(_) | Event::Comment(_) | Event::PI(_) | Event::DocType(_) => {}
            Event::Eof => break,
        }
    }

    if !stack.is_empty() {
        let names = stack
            .iter()
            .map(|frame| frame.element.name.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        return Err(CtdError::Xml(format!(
            "unclosed element(s) at end of document: {names}"
        )));
    }
    let root = root.ok_or_else(|| CtdError::Xml("document has no root element".to_owned()))?;
    if root.name != ROOT_ELEMENT {
        return Err(CtdError::InvalidRoot { found: root.name });
    }
    Ok(RawXmlDocument { root })
}

fn element_from_start(start: &BytesStart<'_>) -> Result<RawXmlElement, CtdError> {
    let mut attributes = Vec::new();
    for attribute in start.attributes() {
        let attribute =
            attribute.map_err(|err| CtdError::Xml(format!("malformed attribute: {err}")))?;
        let name = attribute.key.into_inner().to_owned();
        let value = attribute
            .normalized_value(XmlVersion::Implicit1_0)
            .map_err(|err| CtdError::Xml(format!("malformed attribute '{name}': {err}")))?
            .into_owned();
        attributes.push(RawXmlAttribute { name, value });
    }
    Ok(RawXmlElement {
        name: start.name().into_inner().to_owned(),
        attributes,
        children: Vec::new(),
        raw_xml: None,
    })
}

fn append_element(
    stack: &mut [ParserFrame],
    root: &mut Option<RawXmlElement>,
    element: RawXmlElement,
) -> Result<(), CtdError> {
    if let Some(parent) = stack.last_mut() {
        parent.element.children.push(RawXmlNode::Element(element));
    } else if root.is_some() {
        return Err(CtdError::Xml(
            "multiple root elements are not allowed".to_owned(),
        ));
    } else {
        *root = Some(element);
    }
    Ok(())
}

fn append_text(
    stack: &mut [ParserFrame],
    root: &mut Option<RawXmlElement>,
    text: &str,
) -> Result<(), CtdError> {
    if let Some(parent) = stack.last_mut() {
        push_text(&mut parent.element, text);
    } else if !text.trim().is_empty() {
        if root.is_some() {
            return Err(CtdError::Xml(
                "text outside the root element is not allowed".to_owned(),
            ));
        }
        return Err(CtdError::Xml(
            "non-whitespace text before the root element is not allowed".to_owned(),
        ));
    }
    Ok(())
}

fn push_text(element: &mut RawXmlElement, text: &str) {
    if let Some(RawXmlNode::Text(last)) = element.children.last_mut() {
        last.push_str(text);
    } else if !text.is_empty() {
        element.children.push(RawXmlNode::Text(text.to_owned()));
    }
}

fn project_document(raw: &RawXmlDocument) -> Result<Document, CtdError> {
    let mut document = Document::with_storage_kind(StorageKind::Ctd);
    let mut seen = HashSet::new();
    let mut pending_shared = Vec::new();

    let top_nodes = raw
        .root
        .elements()
        .filter(|element| element.name == "node")
        .collect::<Vec<_>>();
    let mut stack: Vec<(&RawXmlElement, i64)> = top_nodes
        .into_iter()
        .rev()
        .map(|element| (element, 0))
        .collect();

    while let Some((element, parent_id)) = stack.pop() {
        let id = parse_node_id(element)?;
        if !seen.insert(id) {
            return Err(CtdError::DuplicateNodeId(id));
        }
        let master_id = parse_master_id(element);
        let entry = if master_id > 0 {
            pending_shared.push(NodeId::new(id));
            NodeEntry {
                data: NodeData::default(),
                content: NodeContent::default(),
                shared_master_id: Some(NodeId::new(master_id)),
            }
        } else {
            NodeEntry::new(parse_node_data(element), parse_node_content(element, id)?)
        };
        document
            .tree
            .append_child(NodeId::new(parent_id), NodeId::new(id), entry)?;

        let children = element
            .elements()
            .filter(|child| child.name == "node")
            .collect::<Vec<_>>();
        for child in children.into_iter().rev() {
            stack.push((child, id));
        }
    }

    resolve_shared(&mut document, &pending_shared)?;
    document.bookmarks = parse_bookmarks(&raw.root);
    Ok(document)
}

fn parse_node_id(element: &RawXmlElement) -> Result<i64, CtdError> {
    let raw = element.attr("unique_id").unwrap_or("");
    let Some(id) = parse_i64_opt(raw) else {
        return Err(CtdError::InvalidNodeId(0));
    };
    if id <= 0 {
        return Err(CtdError::InvalidNodeId(id));
    }
    Ok(id)
}

fn parse_master_id(element: &RawXmlElement) -> i64 {
    parse_i64_opt(element.attr("master_id").unwrap_or(""))
        .filter(|id| *id > 0)
        .unwrap_or(0)
}

fn parse_node_data(element: &RawXmlElement) -> NodeData {
    let syntax = match element.attr("prog_lang") {
        Some(value) if !value.is_empty() => value.to_owned(),
        _ => RICH_TEXT_SYNTAX.to_owned(),
    };
    let foreground_rgb24 = element
        .attr("foreground")
        .filter(|value| !value.is_empty())
        .map(parse_rgb24_any);
    let custom_icon_id = parse_gint64_from_gstring(element.attr("custom_icon_id").unwrap_or(""));
    NodeData {
        name: element.attr("name").unwrap_or("").to_owned(),
        syntax,
        tags: element.attr("tags").unwrap_or("").to_owned(),
        is_readonly: attr_bool(element, "readonly"),
        custom_icon_id: custom_icon_id as u32,
        is_bold: attr_bool(element, "is_bold"),
        is_italic: attr_bool(element, "is_italic"),
        is_underline: attr_bool(element, "is_underline"),
        is_strikethrough: attr_bool(element, "is_strikethrough"),
        exclude_me_from_search: attr_bool(element, "nosearch_me"),
        exclude_children_from_search: attr_bool(element, "nosearch_ch"),
        foreground_rgb24,
        ts_creation: parse_gint64_from_gstring(element.attr("ts_creation").unwrap_or("")),
        ts_last_save: parse_gint64_from_gstring(element.attr("ts_lastsave").unwrap_or("")),
    }
}

fn parse_node_content(element: &RawXmlElement, node_id: i64) -> Result<NodeContent, CtdError> {
    let mut blocks = Vec::new();
    let mut spans = Vec::new();
    let mut justification: Option<Justification> = None;
    let mut anchors = Vec::new();
    let mut text_chars = 0usize;
    let mut anchor_count = 0usize;

    for slot in element.elements() {
        match slot.name.as_str() {
            "rich_text" => {
                let text = slot.text_content();
                if text.is_empty() {
                    continue;
                }
                let style = parse_span_style(slot);
                let slot_justification = slot.attr("justification").and_then(Justification::parse);
                for segment in text.split_inclusive('\n') {
                    if justification.is_none() {
                        justification = slot_justification;
                    }
                    spans.push(TextSpan::new(segment, style.clone()));
                    if segment.ends_with('\n') {
                        finish_block(&mut blocks, &mut spans, &mut justification);
                    }
                }
                text_chars += text.chars().count();
            }
            "codebox" => {
                let offset = normalized_offset(slot, text_chars, anchor_count);
                anchor_count += 1;
                anchors.push(parse_codebox(slot, offset));
            }
            "table" => {
                let offset = normalized_offset(slot, text_chars, anchor_count);
                anchor_count += 1;
                anchors.push(parse_table(slot, offset));
            }
            "encoded_png" => {
                let offset = normalized_offset(slot, text_chars, anchor_count);
                anchor_count += 1;
                anchors.push(parse_image(slot, offset, node_id)?);
            }
            _ => {}
        }
    }
    finish_block(&mut blocks, &mut spans, &mut justification);

    for anchor in &anchors {
        let offset = anchor.char_offset();
        if offset > text_chars {
            return Err(CtdError::InvalidAnchorOffset {
                node_id,
                offset,
                text_len: text_chars,
            });
        }
    }
    anchors.sort_by_key(AnchoredObject::char_offset);
    Ok(NodeContent::from_parts(blocks, anchors))
}

fn finish_block(
    blocks: &mut Vec<Block>,
    spans: &mut Vec<TextSpan>,
    justification: &mut Option<Justification>,
) {
    if spans.is_empty() {
        *justification = None;
        return;
    }
    blocks.push(Block::new(justification.take(), std::mem::take(spans)));
}

fn parse_span_style(element: &RawXmlElement) -> SpanStyle {
    let weight = (element.attr("weight") == Some("heavy")).then_some(Weight::Heavy);
    let italic = element.attr("style") == Some("italic");
    let underline = element.attr("underline") == Some("single");
    let strikethrough = attr_bool(element, "strikethrough");
    let scale = element.attr("scale").and_then(TextScale::parse);
    let indent = element
        .attr("indent")
        .and_then(parse_i64_opt)
        .and_then(|value| u32::try_from(value).ok());
    let family = element.attr("family").and_then(FontFamily::parse);
    let foreground = non_empty_attr(element, "foreground").map(str::to_owned);
    let background = non_empty_attr(element, "background").map(str::to_owned);
    let invisible = attr_bool(element, "invisible");
    let link = non_empty_attr(element, "link").map(str::to_owned);
    SpanStyle {
        weight,
        italic,
        underline,
        strikethrough,
        scale,
        indent,
        family,
        foreground,
        background,
        invisible,
        link,
    }
}

fn normalized_offset(element: &RawXmlElement, text_chars: usize, prior_anchors: usize) -> usize {
    // Upstream reads XML into a GTK buffer where every earlier anchored widget
    // occupies one buffer character, so XML `char_offset` (and the default
    // position when the attribute is absent) includes `prior_anchors`.
    // The core model uses pure text scalar offsets without widget placeholders.
    let buffer_default = text_chars.saturating_add(prior_anchors);
    let raw = element
        .attr("char_offset")
        .and_then(parse_i64_opt)
        .unwrap_or_else(|| i64::try_from(buffer_default).unwrap_or(i64::MAX));
    let raw = if raw <= 0 {
        0
    } else {
        usize::try_from(raw).unwrap_or(usize::MAX)
    };
    raw.saturating_sub(prior_anchors)
}

fn parse_justification(element: &RawXmlElement) -> Justification {
    element
        .attr("justification")
        .and_then(Justification::parse)
        .unwrap_or(Justification::Left)
}

fn parse_codebox(element: &RawXmlElement, offset: usize) -> AnchoredObject {
    let syntax = match element.attr("syntax_highlighting") {
        Some(value) if !value.is_empty() => value.to_owned(),
        _ => PLAIN_TEXT_SYNTAX.to_owned(),
    };
    AnchoredObject::CodeBox(CodeBox {
        char_offset: offset,
        justification: parse_justification(element),
        text: element.text_content(),
        syntax,
        width: parse_positive_dimension(element.attr("frame_width"), DEFAULT_CODEBOX_WIDTH),
        height: parse_positive_dimension(element.attr("frame_height"), DEFAULT_CODEBOX_HEIGHT),
        width_in_pixels: attr_bool(element, "width_in_pixels"),
        highlight_brackets: attr_bool(element, "highlight_brackets"),
        show_line_numbers: attr_bool(element, "show_line_numbers"),
    })
}

fn parse_table(element: &RawXmlElement, offset: usize) -> AnchoredObject {
    let col_max = parse_positive_dimension(element.attr("col_max"), DEFAULT_TABLE_COL_WIDTH);
    let col_min = match element.attr("col_min").and_then(parse_i64_opt) {
        Some(value) if value > 0 => i32::try_from(value).unwrap_or(col_max),
        _ => col_max,
    };
    let table = Table {
        char_offset: offset,
        justification: parse_justification(element),
        text: element.raw_xml.clone().unwrap_or_default(),
        col_min,
        col_max,
    };
    if attr_bool(element, "is_light") {
        AnchoredObject::TableLight(table)
    } else {
        AnchoredObject::TableHeavy(table)
    }
}

fn parse_image(
    element: &RawXmlElement,
    offset: usize,
    node_id: i64,
) -> Result<AnchoredObject, CtdError> {
    let justification = parse_justification(element);
    let anchor = element.attr("anchor").unwrap_or("");
    if !anchor.is_empty() {
        let state = if is_header_anchor_name(anchor) {
            if element.attr("state") == Some("coll") {
                AnchorExpandedState::Collapsed
            } else {
                AnchorExpandedState::Expanded
            }
        } else {
            AnchorExpandedState::None
        };
        return Ok(AnchoredObject::ImageAnchor(ImageAnchor {
            char_offset: offset,
            justification,
            anchor_name: anchor.to_owned(),
            state,
        }));
    }

    let filename = element.attr("filename").unwrap_or("");
    let text = element.text_content();
    if filename == LATEX_SPECIAL_FILENAME {
        return Ok(AnchoredObject::ImageLatex(ImageLatex {
            char_offset: offset,
            justification,
            latex: text,
        }));
    }
    if !filename.is_empty() {
        let blob = decode_base64(&text, node_id, offset)?;
        let time = parse_i64_opt(element.attr("time").unwrap_or("")).unwrap_or(0);
        return Ok(AnchoredObject::ImageEmbFile(EmbeddedFile {
            char_offset: offset,
            justification,
            file_name: filename.to_owned(),
            blob,
            time,
        }));
    }

    let png = decode_base64(&text, node_id, offset)?;
    Ok(AnchoredObject::ImagePng(ImagePng {
        char_offset: offset,
        justification,
        png,
        link: element.attr("link").unwrap_or("").to_owned(),
    }))
}

fn decode_base64(text: &str, node_id: i64, offset: usize) -> Result<Vec<u8>, CtdError> {
    let cleaned = text
        .chars()
        .filter(|ch| !ch.is_ascii_whitespace())
        .collect::<String>();
    if cleaned.is_empty() {
        return Ok(Vec::new());
    }
    BASE64_STANDARD
        .decode(cleaned.as_bytes())
        .map_err(|err| CtdError::InvalidBase64 {
            node_id,
            offset,
            message: err.to_string(),
        })
}

fn resolve_shared(document: &mut Document, pending: &[NodeId]) -> Result<(), CtdError> {
    let mut ids = pending.to_vec();
    ids.sort_unstable();
    for start in ids {
        let mut path = Vec::new();
        let mut current = start;
        let base = loop {
            if path.contains(&current) {
                return Err(CtdError::SharedMasterCycle(current.raw()));
            }
            let entry = document
                .tree
                .get(current)
                .cloned()
                .ok_or(CtdError::MissingMaster {
                    node_id: current.raw(),
                    master_id: current.raw(),
                })?;
            match entry.shared_master_id {
                Some(master) => {
                    path.push(current);
                    if !document.tree.contains(master) {
                        return Err(CtdError::MissingMaster {
                            node_id: current.raw(),
                            master_id: master.raw(),
                        });
                    }
                    current = master;
                }
                None => break entry,
            }
        };
        for shared_id in path.into_iter().rev() {
            let existing =
                document
                    .tree
                    .get(shared_id)
                    .cloned()
                    .ok_or(CtdError::MissingMaster {
                        node_id: shared_id.raw(),
                        master_id: shared_id.raw(),
                    })?;
            *document
                .tree
                .get_mut(shared_id)
                .expect("shared id was present in the tree") = NodeEntry {
                data: base.data.clone(),
                content: base.content.clone(),
                shared_master_id: existing.shared_master_id,
            };
        }
    }
    Ok(())
}

fn parse_bookmarks(root: &RawXmlElement) -> Vec<Bookmark> {
    let mut seen = HashSet::new();
    let mut bookmarks = Vec::new();
    for element in root
        .elements()
        .filter(|element| element.name == "bookmarks")
    {
        let list = element.attr("list").unwrap_or("");
        for token in list.split(',') {
            let Some(node_id) = parse_i64_opt(token) else {
                continue;
            };
            if node_id <= 0 || !seen.insert(node_id) {
                continue;
            }
            bookmarks.push(Bookmark::new(
                NodeId::new(node_id),
                i64::try_from(bookmarks.len() + 1).unwrap_or(i64::MAX),
            ));
        }
    }
    bookmarks
}

fn attr_bool(element: &RawXmlElement, name: &str) -> bool {
    element.attr(name).is_some_and(is_str_true)
}

fn non_empty_attr<'a>(element: &'a RawXmlElement, name: &str) -> Option<&'a str> {
    element.attr(name).filter(|value| !value.is_empty())
}

fn is_str_true(value: &str) -> bool {
    value.eq_ignore_ascii_case("true") || value == "1"
}

fn parse_positive_dimension(raw: Option<&str>, default: i32) -> i32 {
    match raw.and_then(parse_i64_opt) {
        Some(value) => i32::try_from(value)
            .ok()
            .filter(|value| *value > 0)
            .unwrap_or(default),
        None => default,
    }
}

fn parse_gint64_from_gstring(raw: &str) -> i64 {
    let hex = raw.contains("0x");
    parse_i64_prefix(raw, hex)
}

fn parse_i64_opt(raw: &str) -> Option<i64> {
    parse_i64_prefix_opt(raw, false)
}

fn parse_i64_prefix(raw: &str, hex: bool) -> i64 {
    parse_i64_prefix_opt(raw, hex).unwrap_or(0)
}

fn parse_i64_prefix_opt(raw: &str, hex: bool) -> Option<i64> {
    let trimmed = raw.trim_start_matches(|ch: char| ch.is_ascii_whitespace());
    let (negative, mut digits) = match trimmed.as_bytes().first() {
        Some(b'-') => (true, &trimmed[1..]),
        Some(b'+') => (false, &trimmed[1..]),
        _ => (false, trimmed),
    };
    let radix = if hex {
        if let Some(rest) = digits
            .strip_prefix("0x")
            .or_else(|| digits.strip_prefix("0X"))
        {
            digits = rest;
        }
        16
    } else {
        10
    };
    let mut found = false;
    let mut magnitude: u128 = 0;
    for ch in digits.chars() {
        let Some(digit) = ch.to_digit(radix) else {
            break;
        };
        found = true;
        magnitude = magnitude
            .saturating_mul(u128::from(radix))
            .saturating_add(u128::from(digit));
    }
    if !found {
        return None;
    }
    let max_positive = i64::MAX as u128;
    let max_negative = (i64::MAX as u128) + 1;
    if negative {
        if magnitude >= max_negative {
            Some(i64::MIN)
        } else {
            Some(-(magnitude as i64))
        }
    } else if magnitude > max_positive {
        Some(i64::MAX)
    } else {
        Some(magnitude as i64)
    }
}

fn parse_rgb24_any(raw: &str) -> Rgb24 {
    let scan = raw.strip_prefix('#').unwrap_or(raw);
    let value = match scan.len() {
        12 => match (
            parse_hex_channel(&scan[0..4]),
            parse_hex_channel(&scan[4..8]),
            parse_hex_channel(&scan[8..12]),
        ) {
            (Some(r), Some(g), Some(b)) => ((r >> 8) << 16) | ((g >> 8) << 8) | (b >> 8),
            _ => 0,
        },
        6 => parse_hex_channel(scan).unwrap_or(0) & 0x00FF_FFFF,
        3 => {
            let mut channels = [0u32; 3];
            let mut ok = true;
            for (index, byte) in scan.bytes().enumerate() {
                let Some(digit) = (byte as char).to_digit(16) else {
                    ok = false;
                    break;
                };
                channels[index] = digit * 0x11;
            }
            if ok {
                (channels[0] << 16) | (channels[1] << 8) | channels[2]
            } else {
                0
            }
        }
        _ => 0,
    };
    Rgb24::from_masked(value)
}

fn parse_hex_channel(text: &str) -> Option<u32> {
    if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(text, 16).ok()
}

fn is_header_anchor_name(name: &str) -> bool {
    let Some(rest) = name.strip_prefix('h') else {
        return false;
    };
    let Some((level, suffix)) = rest.split_once('-') else {
        return false;
    };
    matches!(level.as_bytes(), [b'1'..=b'6'])
        && !suffix.is_empty()
        && suffix.bytes().all(|byte| byte.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(tree: &ct_core::NodeTree, parent: NodeId) -> Vec<i64> {
        tree.children_of(parent)
            .unwrap()
            .iter()
            .map(|id| id.raw())
            .collect()
    }

    fn fixture_path(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../ct-testkit/fixtures")
            .join(name)
    }

    #[test]
    fn ctd_read_document_fixture_full_model() {
        let loaded = load_ctd(fixture_path("test_документ.ctd")).expect("fixture loads");
        let doc = &loaded.document;
        assert_eq!(doc.storage_kind, Some(StorageKind::Ctd));
        assert_eq!(doc.tree.len(), 10);
        assert_eq!(ids(&doc.tree, NodeId::ROOT), vec![1, 2, 4, 10, 5]);
        assert_eq!(ids(&doc.tree, NodeId::new(2)), vec![3, 6, 7]);
        assert_eq!(ids(&doc.tree, NodeId::new(6)), vec![8, 9]);

        let n1 = doc.node(NodeId::new(1)).unwrap();
        assert_eq!(n1.data.syntax, PLAIN_TEXT_SYNTAX);
        assert_eq!(n1.content.plain_text(), "ciao plain\nйцукенгшщз");
        assert_eq!(n1.content.blocks.len(), 2);

        let n2 = doc.node(NodeId::new(2)).unwrap();
        assert_eq!(n2.data.syntax, RICH_TEXT_SYNTAX);
        assert_eq!(
            n2.content.plain_text(),
            "ciao rich\nfore\nback\nbold\nitalic\nunder\nstrike\nh1\nh2\nh3\nh4\nh5\nh6\nsmall\nasuper\nasub\nmono\n"
        );
        assert_eq!(n2.content.blocks.len(), 17);
        assert_eq!(
            n2.content.blocks[0].justification,
            Some(Justification::Fill)
        );
        assert_eq!(
            n2.content.blocks[1].spans[0].style.foreground.as_deref(),
            Some("#ffff00000000")
        );
        assert_eq!(
            n2.content.blocks[2].spans[0].style.background.as_deref(),
            Some("#e6e6e6e6fafa")
        );
        assert_eq!(
            n2.content.blocks[3].justification,
            Some(Justification::Center)
        );
        assert_eq!(
            n2.content.blocks[3].spans[0].style.weight,
            Some(Weight::Heavy)
        );
        assert!(n2.content.blocks[4].spans[0].style.italic);
        assert_eq!(
            n2.content.blocks[5].justification,
            Some(Justification::Right)
        );
        assert!(n2.content.blocks[5].spans[0].style.underline);
        assert!(n2.content.blocks[6].spans[0].style.strikethrough);
        assert_eq!(
            n2.content.blocks[7].spans[0].style.scale,
            Some(TextScale::H1)
        );
        assert_eq!(
            n2.content.blocks[12].spans[0].style.scale,
            Some(TextScale::H6)
        );
        assert_eq!(
            n2.content.blocks[13].spans[0].style.scale,
            Some(TextScale::Small)
        );
        assert_eq!(n2.content.blocks[14].spans[0].style.indent, Some(1));
        assert_eq!(
            n2.content.blocks[14].spans[1].style.scale,
            Some(TextScale::Sup)
        );
        assert_eq!(n2.content.blocks[15].spans[0].style.indent, Some(2));
        assert_eq!(
            n2.content.blocks[15].spans[1].style.scale,
            Some(TextScale::Sub)
        );
        assert_eq!(
            n2.content.blocks[16].spans[0].style.family,
            Some(FontFamily::Monospace)
        );

        let n4 = doc.node(NodeId::new(4)).unwrap();
        assert!(n4.data.is_readonly);
        assert_eq!(n4.data.custom_icon_id, 45);
        assert!(n4.data.is_bold);
        assert_eq!(
            n4.data.foreground_rgb24,
            Some(Rgb24::from_masked(0xFF_0000))
        );
        assert!(!n4.data.is_italic);
        assert_eq!(n4.data.is_ro_bits().bits(), 91);
        assert_eq!(n4.data.is_richtxt_bits().bits(), 133_693_447);

        let n5 = doc.node(NodeId::new(5)).unwrap();
        assert_eq!(n5.content.anchors.len(), 7);
        assert_eq!(n5.content.plain_text().chars().count(), 201);
        assert!(n5.content.has_codebox() && n5.content.has_table() && n5.content.has_image());
        let AnchoredObject::CodeBox(codebox) = &n5.content.anchors[0] else {
            panic!("expected codebox");
        };
        assert_eq!(codebox.char_offset, 28);
        assert_eq!(codebox.syntax, "python");
        assert_eq!(codebox.width, 297);
        assert_eq!(codebox.height, 50);
        assert_eq!(
            codebox.text,
            "def test_function:\n    print \"hi there йцукенгшщз\""
        );
        let AnchoredObject::ImageAnchor(anchor) = &n5.content.anchors[1] else {
            panic!("expected anchor");
        };
        assert_eq!(anchor.char_offset, 38);
        assert_eq!(anchor.anchor_name, "йцукенгшщз");
        assert_eq!(anchor.state, AnchorExpandedState::None);
        let AnchoredObject::TableHeavy(heavy) = &n5.content.anchors[2] else {
            panic!("expected heavy table");
        };
        assert_eq!(heavy.char_offset, 47);
        assert!(heavy.text.starts_with("<table "));
        assert!(heavy.text.contains("is_light=\"0\"") || !heavy.text.contains("is_light=\"1\""));
        let AnchoredObject::TableLight(light) = &n5.content.anchors[3] else {
            panic!("expected light table");
        };
        assert_eq!(light.char_offset, 48);
        assert!(light.text.contains("is_light=\"1\""));
        let AnchoredObject::ImagePng(png) = &n5.content.anchors[4] else {
            panic!("expected png");
        };
        assert_eq!(png.char_offset, 57);
        assert_eq!(png.link, "webs http://www.ansa.it");
        assert_eq!(png.png.len(), 2870);
        let AnchoredObject::ImageEmbFile(emb) = &n5.content.anchors[5] else {
            panic!("expected embedded file");
        };
        assert_eq!(emb.char_offset, 74);
        assert_eq!(emb.file_name, "йцукенгшщз.txt");
        assert_eq!(emb.blob.len(), 21);
        assert_eq!(emb.time, 1_565_442_560);
        let AnchoredObject::ImageLatex(latex) = &n5.content.anchors[6] else {
            panic!("expected latex");
        };
        assert_eq!(latex.char_offset, 92);
        assert_eq!(latex.latex.len(), 87);
        assert!(latex.latex.contains("$a^2+b^2=c^2$"));

        let n6 = doc.node(NodeId::new(6)).unwrap();
        assert!(n6.data.exclude_me_from_search && n6.data.exclude_children_from_search);
        let n8 = doc.node(NodeId::new(8)).unwrap();
        assert_eq!(n8.data.level_bits().bits(), 1);
        let n9 = doc.node(NodeId::new(9)).unwrap();
        assert_eq!(n9.data.level_bits().bits(), 2);

        let shared = doc.node(NodeId::new(10)).unwrap();
        assert_eq!(shared.shared_master_id, Some(NodeId::new(5)));
        assert_eq!(shared.data, n5.data);
        assert_eq!(shared.content, n5.content);
        assert_eq!(
            doc.bookmarks,
            vec![
                Bookmark::new(NodeId::new(1), 1),
                Bookmark::new(NodeId::new(2), 2),
            ]
        );
        assert_eq!(doc.sorted_bookmarks(), doc.bookmarks);
    }

    #[test]
    fn ctd_read_pdf_unicode_link_fixture() {
        let loaded = load_ctd(fixture_path("test_pdf_unicode_link.ctd")).expect("fixture loads");
        let doc = &loaded.document;
        assert_eq!(doc.tree.len(), 1);
        let node = doc.node(NodeId::new(1)).unwrap();
        assert_eq!(node.data.name, "Unicode file link");
        let text = node.content.plain_text();
        assert!(text.contains("D:\\foo\\bar (résumé).txt"));
        assert!(text.contains("C:\\foo\\a#b&c'd%.txt"));
        let links = node
            .content
            .blocks
            .iter()
            .flat_map(|block| block.spans.iter())
            .filter_map(|span| span.style.link.as_deref())
            .collect::<Vec<_>>();
        assert_eq!(links.len(), 4);
        assert_eq!(
            links
                .iter()
                .filter(|link| link.starts_with("file "))
                .count(),
            3
        );
        assert_eq!(
            links
                .iter()
                .filter(|link| link.starts_with("fold "))
                .count(),
            1
        );
        assert!(links.contains(&"file QzpcZm9vXGEjYiZjJ2QlLnR4dA=="));
        assert!(node.content.anchors.is_empty());
    }

    #[test]
    fn ctd_read_multi_node_fixture_tree_and_shared() {
        let loaded = load_ctd(fixture_path("MULTI_NODE_TEST_FIXTURE.ctd")).expect("fixture loads");
        let doc = &loaded.document;
        assert_eq!(doc.tree.len(), 46);
        assert_eq!(ids(&doc.tree, NodeId::ROOT), vec![1, 7, 11, 42, 45, 46]);
        assert_eq!(ids(&doc.tree, NodeId::new(1)), vec![2, 4, 6]);
        assert_eq!(ids(&doc.tree, NodeId::new(2)), vec![3]);
        assert_eq!(ids(&doc.tree, NodeId::new(7)), vec![8, 9, 10]);
        assert_eq!(ids(&doc.tree, NodeId::new(11)).len(), 30);
        assert_eq!(doc.tree.sequence_of(NodeId::new(41)).unwrap(), 30);
        assert_eq!(ids(&doc.tree, NodeId::new(42)), vec![43, 44]);
        assert!(doc.bookmarks.is_empty());

        let shared = doc.node(NodeId::new(9)).unwrap();
        let master = doc.node(NodeId::new(2)).unwrap();
        assert_eq!(shared.shared_master_id, Some(NodeId::new(2)));
        assert_eq!(shared.data, master.data);
        assert_eq!(shared.content, master.content);
        // MULTI_NODE fixture was written before italic/underline/strikethrough node attrs.
        assert!(
            !master.data.is_italic && !master.data.is_underline && !master.data.is_strikethrough
        );
        assert_eq!(master.data.name, "A");
        assert_eq!(master.content.anchors.len(), 3);
        let AnchoredObject::CodeBox(codebox) = &master.content.anchors[0] else {
            panic!("expected codebox");
        };
        assert_eq!(
            (codebox.char_offset, codebox.width, codebox.height),
            (18, 297, 50)
        );
        assert_eq!(codebox.syntax, "python");
        assert!(
            codebox.width_in_pixels && codebox.highlight_brackets && !codebox.show_line_numbers
        );
        let AnchoredObject::TableHeavy(table) = &master.content.anchors[1] else {
            panic!("expected heavy table");
        };
        assert_eq!(table.char_offset, 27);
        assert_eq!((table.col_min, table.col_max), (60, 60));
        assert!(table.text.contains("col_widths=\"105,75\""));
        let AnchoredObject::ImagePng(png) = &master.content.anchors[2] else {
            panic!("expected png");
        };
        assert_eq!(png.char_offset, 36);
        assert!(!png.png.is_empty());
        let read_only = doc.node(NodeId::new(10)).unwrap();
        assert!(read_only.data.is_readonly);
        assert_eq!(read_only.data.name, "Read-only");
        let plain = doc.node(NodeId::new(4)).unwrap();
        assert_eq!(plain.data.syntax, PLAIN_TEXT_SYNTAX);
        assert_eq!(plain.content.plain_text(), "only B\n");
        assert!(plain.content.anchors.is_empty());
    }

    #[test]
    fn ctd_read_empty_bookmarks_and_missing_legacy_attrs() {
        let xml = r##"<cherrytree><node unique_id="1" name="n" readonly="true" custom_icon_id="7" is_bold="1" foreground="#ff00ff" ts_creation="10"><bookmarks list=""/><rich_text>hi</rich_text><codebox char_offset="2">cb</codebox></node><bookmarks list=""/></cherrytree>"##;
        let loaded = parse_ctd_str(xml).expect("synthetic XML loads");
        let doc = &loaded.document;
        let node = doc.node(NodeId::new(1)).unwrap();
        assert_eq!(node.data.syntax, RICH_TEXT_SYNTAX);
        assert!(node.data.is_readonly);
        assert_eq!(node.data.custom_icon_id, 7);
        assert!(node.data.is_bold);
        assert!(!node.data.is_italic && !node.data.is_underline && !node.data.is_strikethrough);
        assert_eq!(
            node.data.foreground_rgb24,
            Some(Rgb24::from_masked(0xFF00FF))
        );
        assert_eq!(node.data.ts_creation, 10);
        assert_eq!(node.data.ts_last_save, 0);
        let AnchoredObject::CodeBox(codebox) = &node.content.anchors[0] else {
            panic!("expected codebox");
        };
        assert_eq!(
            (codebox.width, codebox.height, codebox.syntax.as_str()),
            (
                DEFAULT_CODEBOX_WIDTH,
                DEFAULT_CODEBOX_HEIGHT,
                PLAIN_TEXT_SYNTAX
            )
        );
        assert!(doc.bookmarks.is_empty());
        assert_eq!(loaded.raw.root.name, ROOT_ELEMENT);
    }

    #[test]
    fn ctd_read_table_keeps_exact_source_xml_and_light_flag() {
        let xml = r#"<cherrytree><node unique_id="1" name="n"><rich_text>abc</rich_text><table char_offset="1" justification="center" col_min="42" col_max="84" is_light="1"><row><cell>a&amp;b</cell></row></table></node></cherrytree>"#;
        let loaded = parse_ctd_str(xml).expect("synthetic XML loads");
        let node = loaded.document.node(NodeId::new(1)).unwrap();
        let AnchoredObject::TableLight(table) = &node.content.anchors[0] else {
            panic!("expected light table");
        };
        assert_eq!(
            (table.char_offset, table.col_min, table.col_max),
            (1, 42, 84)
        );
        assert_eq!(table.justification, Justification::Center);
        assert_eq!(
            table.text,
            "<table char_offset=\"1\" justification=\"center\" col_min=\"42\" col_max=\"84\" is_light=\"1\"><row><cell>a&amp;b</cell></row></table>"
        );
        let table_element = loaded
            .raw
            .root
            .elements()
            .find(|e| e.name == "node")
            .unwrap()
            .elements()
            .find(|e| e.name == "table")
            .unwrap();
        assert_eq!(table_element.raw_xml.as_deref(), Some(table.text.as_str()));
    }

    #[test]
    fn ctd_read_image_classification_state_and_base64() {
        let xml = r#"<cherrytree><node unique_id="1" name="n"><rich_text>0123456789</rich_text><encoded_png char_offset="0" anchor="h1-2" state="coll"/><encoded_png char_offset="1" anchor="h7-2" state="coll"/><encoded_png char_offset="2" filename="__ct_special.tex">x^2 &amp; y</encoded_png><encoded_png char_offset="3" filename="a b.txt" time="123">aGVsbG8=</encoded_png><encoded_png char_offset="4" link="webs http://e">iVBORw==</encoded_png></node></cherrytree>"#;
        let loaded = parse_ctd_str(xml).expect("synthetic XML loads");
        let node = loaded.document.node(NodeId::new(1)).unwrap();
        assert_eq!(node.content.anchors.len(), 5);
        assert!(
            matches!(&node.content.anchors[0], AnchoredObject::ImageAnchor(a) if a.anchor_name == "h1-2" && a.state == AnchorExpandedState::Collapsed)
        );
        assert!(
            matches!(&node.content.anchors[1], AnchoredObject::ImageAnchor(a) if a.anchor_name == "h7-2" && a.state == AnchorExpandedState::None)
        );
        assert!(
            matches!(&node.content.anchors[2], AnchoredObject::ImageLatex(l) if l.latex == "x^2 & y")
        );
        assert!(
            matches!(&node.content.anchors[3], AnchoredObject::ImageEmbFile(e) if e.file_name == "a b.txt" && e.blob == b"hello" && e.time == 123)
        );
        assert!(
            matches!(&node.content.anchors[4], AnchoredObject::ImagePng(i) if i.link == "webs http://e" && i.png == b"\x89PNG")
        );
    }

    #[test]
    fn ctd_read_handles_bom_entities_cdata_comments_and_forward_shared_chain() {
        let mut bytes = vec![0xEF, 0xBB, 0xBF];
        bytes.extend_from_slice(
            br#"<?xml version="1.0" encoding="UTF-8"?><cherrytree><!-- ignored --><bookmarks list="2, 1,2, abc,0"/><node unique_id="5" name="master"><rich_text><![CDATA[x < y]]> &amp; &#x41;</rich_text></node><node unique_id="1" master_id="5"/><node unique_id="2" master_id="1"/></cherrytree>"#,
        );
        let loaded = parse_ctd_bytes(&bytes).expect("BOM/forward-ref XML loads");
        let doc = &loaded.document;
        assert_eq!(ids(&doc.tree, NodeId::ROOT), vec![5, 1, 2]);
        let master = doc.node(NodeId::new(5)).unwrap();
        assert_eq!(master.content.plain_text(), "x < y & A");
        for id in [1, 2] {
            let shared = doc.node(NodeId::new(id)).unwrap();
            assert_eq!(shared.data, master.data);
            assert_eq!(shared.content, master.content);
        }
        assert_eq!(
            doc.node(NodeId::new(1)).unwrap().shared_master_id,
            Some(NodeId::new(5))
        );
        assert_eq!(
            doc.node(NodeId::new(2)).unwrap().shared_master_id,
            Some(NodeId::new(1))
        );
        assert_eq!(
            doc.bookmarks,
            vec![
                Bookmark::new(NodeId::new(2), 1),
                Bookmark::new(NodeId::new(1), 2),
            ]
        );
        assert_eq!(loaded.raw.root.elements().count(), 4);
    }

    #[test]
    fn ctd_read_missing_offsets_default_to_normalized_text_position() {
        let xml = r#"<cherrytree><node unique_id="1" name="n"><rich_text>abc</rich_text><codebox>c1</codebox><table><row><cell>x</cell></row></table><encoded_png></encoded_png></node></cherrytree>"#;
        let loaded = parse_ctd_str(xml).expect("default offset XML loads");
        let node = loaded.document.node(NodeId::new(1)).unwrap();
        assert_eq!(node.content.anchors.len(), 3);
        assert_eq!(
            node.content
                .anchors
                .iter()
                .map(|a| a.char_offset())
                .collect::<Vec<_>>(),
            vec![3, 3, 3]
        );
        assert!(matches!(
            node.content.anchors[0],
            AnchoredObject::CodeBox(_)
        ));
        assert!(matches!(
            node.content.anchors[1],
            AnchoredObject::TableHeavy(_)
        ));
        assert!(matches!(
            node.content.anchors[2],
            AnchoredObject::ImagePng(_)
        ));
    }

    #[test]
    fn ctd_read_reports_missing_master_and_cycle_details() {
        let xml = r#"<cherrytree><node unique_id="1" name="n"/><node unique_id="2" master_id="3"/><node unique_id="3" master_id="2"/></cherrytree>"#;
        let err = parse_ctd_str(xml).unwrap_err();
        assert!(
            matches!(
                err,
                CtdError::SharedMasterCycle(2) | CtdError::SharedMasterCycle(3)
            ),
            "{err}"
        );
    }

    #[test]
    fn ctd_read_errors_are_reported() {
        assert!(
            matches!(parse_ctd_bytes(b"<other/>"), Err(CtdError::InvalidRoot { found }) if found == "other")
        );
        assert!(matches!(
            parse_ctd_bytes(b"<cherrytree><node unique_id=\"0\"/></cherrytree>"),
            Err(CtdError::InvalidNodeId(0))
        ));
        assert!(matches!(
            parse_ctd_bytes(
                b"<cherrytree><node unique_id=\"1\"/><node unique_id=\"1\"/></cherrytree>"
            ),
            Err(CtdError::DuplicateNodeId(1))
        ));
        assert!(matches!(
            parse_ctd_str(r#"<cherrytree><node unique_id="1" master_id="99"/></cherrytree>"#),
            Err(CtdError::MissingMaster {
                node_id: 1,
                master_id: 99
            })
        ));
        assert!(matches!(
            parse_ctd_str(
                r#"<cherrytree><node unique_id="1" master_id="2"/><node unique_id="2" master_id="1"/></cherrytree>"#
            ),
            Err(CtdError::SharedMasterCycle(_))
        ));
        assert!(matches!(
            parse_ctd_str(
                r#"<cherrytree><node unique_id="1"><rich_text>abc</rich_text><codebox char_offset="4">x</codebox></node></cherrytree>"#
            ),
            Err(CtdError::InvalidAnchorOffset {
                node_id: 1,
                offset: 4,
                text_len: 3
            })
        ));
        assert!(matches!(
            parse_ctd_str(
                r#"<cherrytree><node unique_id="1"><rich_text>abc</rich_text><encoded_png char_offset="1">***</encoded_png></node></cherrytree>"#
            ),
            Err(CtdError::InvalidBase64 {
                node_id: 1,
                offset: 1,
                ..
            })
        ));
        assert!(matches!(
            parse_ctd_bytes(b"<cherrytree><node"),
            Err(CtdError::Xml(_))
        ));
        assert!(matches!(
            parse_ctd_bytes(&[0xff, 0xfe]),
            Err(CtdError::InvalidUtf8(_))
        ));
    }

    #[test]
    fn ctd_read_header_anchor_and_rgb_helpers() {
        assert!(is_header_anchor_name("h1-1"));
        assert!(is_header_anchor_name("h6-42"));
        assert!(!is_header_anchor_name("h0-1"));
        assert!(!is_header_anchor_name("h7-1"));
        assert!(!is_header_anchor_name("h1-1x"));
        assert!(!is_header_anchor_name("xh1-1"));
        assert_eq!(
            parse_rgb24_any("#ffff00000000"),
            Rgb24::from_masked(0xFF_0000)
        );
        assert_eq!(parse_rgb24_any("#123456"), Rgb24::from_masked(0x12_3456));
        assert_eq!(parse_rgb24_any("#abc"), Rgb24::from_masked(0xAA_BB_CC));
        assert_eq!(parse_rgb24_any("bogus"), Rgb24::from_masked(0));
    }
}

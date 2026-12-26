//! Minimal `.ctd` comparison harness for T1.3.
//!
//! The truth side parses the original XML independently (its own event/DOM
//! parser and XML attribute decoding) and builds the canonical document
//! directly; the loaded side is built from the `ct-core` document produced by
//! `ct-storage::ctd::load_ctd`. T1.7 later unifies the full fixture matrix.

use std::collections::HashSet;
use std::path::Path;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use ct_core::{
    AnchorExpandedState, AnchoredObject, Justification, NodeData, NodeId, PLAIN_TEXT_SYNTAX,
    RICH_TEXT_SYNTAX, Rgb24,
};
use ct_storage::ctd::{CtdLoadResult, load_ctd};
use quick_xml::XmlVersion;
use quick_xml::events::{BytesStart, Event};
use quick_xml::reader::Reader;
use serde_json::{Value, json};

use crate::compare::{CompareReport, diff_values};
use crate::sha256_bytes;

const DEFAULT_CODEBOX_WIDTH: i32 = 500;
const DEFAULT_CODEBOX_HEIGHT: i32 = 100;
const DEFAULT_TABLE_COL_WIDTH: i32 = 60;
const LATEX_SPECIAL_FILENAME: &str = "__ct_special.tex";

/// Compare one `.ctd` fixture: independent XML truth vs loaded model projection.
pub(crate) fn compare_ctd_fixture(
    fixture: &str,
    path: &Path,
    with_timestamps: bool,
) -> Result<CompareReport, String> {
    let loaded = load_ctd(path).map_err(|err| format!("cannot load {fixture}: {err}"))?;
    let source = std::fs::read_to_string(path)
        .map_err(|err| format!("cannot read XML truth for {fixture}: {err}"))?;
    let truth_doc = truth_canonical_document(&source, with_timestamps)
        .map_err(|err| format!("cannot build XML truth for {fixture}: {err}"))?;
    let loaded_doc = loaded_canonical_document(&loaded, with_timestamps);
    let mut differences = Vec::new();
    diff_values("", &truth_doc, &loaded_doc, &mut differences);
    let exact = differences.is_empty();
    Ok(CompareReport {
        fixture: fixture.to_owned(),
        storage_kind: "ctd".to_owned(),
        exact,
        difference_count: differences.len(),
        differences,
    })
}

// ---------------------------------------------------------------------------
// Loaded side: built from the `ct-core` Document projection.
// ---------------------------------------------------------------------------

fn loaded_canonical_document(loaded: &CtdLoadResult, with_timestamps: bool) -> Value {
    let doc = &loaded.document;
    let mut nodes = Vec::new();
    let mut codeboxes = Vec::new();
    let mut grids = Vec::new();
    let mut images = Vec::new();
    let mut children = Vec::new();

    for (id, entry) in doc.tree.nodes() {
        if entry.shared_master_id.is_none() {
            nodes.push(loaded_node_json(
                id,
                &entry.data,
                &entry.content,
                with_timestamps,
            ));
        }
        let parent = doc.tree.parent_of(id).expect("model tree parent");
        let sequence = doc.tree.sequence_of(id).expect("model tree sequence");
        let master_id = entry.shared_master_id.map_or(0, NodeId::raw);
        children.push((
            parent.raw(),
            sequence,
            id.raw(),
            json!({
                "node_id": id.raw(),
                "father_id": parent.raw(),
                "sequence": sequence,
                "master_id": master_id,
            }),
        ));

        if entry.shared_master_id.is_some() {
            continue;
        }
        let node_id = id.raw();
        for anchor in &entry.content.anchors {
            let offset = anchor.char_offset() as i64;
            let justification = anchor.justification().as_str();
            match anchor {
                AnchoredObject::CodeBox(box_) => codeboxes.push((
                    node_id,
                    offset,
                    json!({
                        "node_id": node_id,
                        "offset": offset,
                        "justification": justification,
                        "txt": box_.text,
                        "syntax": box_.syntax,
                        "width": box_.width,
                        "height": box_.height,
                        "is_width_pix": box_.width_in_pixels,
                        "do_highl_bra": box_.highlight_brackets,
                        "do_show_linenum": box_.show_line_numbers,
                    }),
                )),
                AnchoredObject::TableHeavy(table) => {
                    grids.push((
                        node_id,
                        offset,
                        json!({
                            "node_id": node_id,
                            "offset": offset,
                            "justification": justification,
                            "txt": table.text,
                            "col_min": table.col_min,
                            "col_max": table.col_max,
                            "is_light": false,
                        }),
                    ));
                }
                AnchoredObject::TableLight(table) => {
                    grids.push((
                        node_id,
                        offset,
                        json!({
                            "node_id": node_id,
                            "offset": offset,
                            "justification": justification,
                            "txt": table.text,
                            "col_min": table.col_min,
                            "col_max": table.col_max,
                            "is_light": true,
                        }),
                    ));
                }
                AnchoredObject::ImagePng(png) => images.push((
                    node_id,
                    offset,
                    loaded_image_json(
                        node_id,
                        offset,
                        justification,
                        "",
                        &png.png,
                        "",
                        &png.link,
                        None,
                        with_timestamps,
                    ),
                )),
                AnchoredObject::ImageAnchor(anchor) => images.push((
                    node_id,
                    offset,
                    loaded_image_json(
                        node_id,
                        offset,
                        justification,
                        &anchor.anchor_name,
                        &[],
                        "",
                        if anchor.state == AnchorExpandedState::Collapsed {
                            "state:coll"
                        } else {
                            ""
                        },
                        None,
                        with_timestamps,
                    ),
                )),
                AnchoredObject::ImageLatex(latex) => images.push((
                    node_id,
                    offset,
                    loaded_image_json(
                        node_id,
                        offset,
                        justification,
                        "",
                        latex.latex.as_bytes(),
                        LATEX_SPECIAL_FILENAME,
                        "",
                        None,
                        with_timestamps,
                    ),
                )),
                AnchoredObject::ImageEmbFile(file) => images.push((
                    node_id,
                    offset,
                    loaded_image_json(
                        node_id,
                        offset,
                        justification,
                        "",
                        &file.blob,
                        &file.file_name,
                        "",
                        Some(file.time),
                        with_timestamps,
                    ),
                )),
                AnchoredObject::Link(link) => images.push((
                    node_id,
                    offset,
                    loaded_image_json(
                        node_id,
                        offset,
                        justification,
                        "",
                        &[],
                        "",
                        &link.target,
                        None,
                        with_timestamps,
                    ),
                )),
            }
        }
    }

    sort_anchor_entries(&mut codeboxes);
    sort_anchor_entries(&mut grids);
    sort_anchor_entries(&mut images);
    children.sort_by_key(|(father, sequence, node, _)| (*father, *sequence, *node));

    let mut bookmarks = doc
        .bookmarks
        .iter()
        .map(|bookmark| {
            (
                bookmark.node_id.raw(),
                bookmark.sequence,
                json!({"node_id": bookmark.node_id.raw(), "sequence": bookmark.sequence}),
            )
        })
        .collect::<Vec<_>>();
    bookmarks.sort_by_key(|(node_id, sequence, _)| (*node_id, *sequence));

    json!({
        "storage_kind": "ctd",
        "nodes": nodes,
        "codeboxes": codeboxes.into_iter().map(|(_, _, value)| value).collect::<Vec<_>>(),
        "grids": grids.into_iter().map(|(_, _, value)| value).collect::<Vec<_>>(),
        "images": images.into_iter().map(|(_, _, value)| value).collect::<Vec<_>>(),
        "children": children.into_iter().map(|(_, _, _, value)| value).collect::<Vec<_>>(),
        "bookmarks": bookmarks.into_iter().map(|(_, _, value)| value).collect::<Vec<_>>(),
    })
}

fn loaded_node_json(
    id: NodeId,
    data: &NodeData,
    content: &ct_core::NodeContent,
    with_timestamps: bool,
) -> Value {
    let is_ro = data.is_ro_bits().bits() as i64;
    let is_richtxt = data.is_richtxt_bits().bits() as i64;
    let level = data.level_bits().bits() as i64;
    json!({
        "node_id": id.raw(),
        "name": data.name,
        "txt": content.plain_text(),
        "syntax": data.syntax,
        "tags": data.tags,
        "is_ro": {
            "raw": is_ro,
            "custom_icon_id": (is_ro >> 1) & 0xFFFF_FFFF,
            "is_readonly": (is_ro & 1) != 0,
        },
        "is_richtxt": {
            "raw": is_richtxt,
            "is_bold": ((is_richtxt >> 1) & 1) != 0,
            "is_italic": ((is_richtxt >> 27) & 1) != 0,
            "is_underline": ((is_richtxt >> 28) & 1) != 0,
            "is_strike": ((is_richtxt >> 29) & 1) != 0,
            "foreground_set": ((is_richtxt >> 2) & 1) != 0,
            "foreground_rgb24": (is_richtxt >> 3) & 0x00FF_FFFF,
            "is_rich": (is_richtxt & 1) != 0,
        },
        "has_codebox": content.has_codebox(),
        "has_table": content.has_table(),
        "has_image": content.has_image(),
        "level": {
            "raw": level,
            "exclude_child_from_search": ((level >> 1) & 1) != 0,
            "exclude_me_from_search": (level & 1) != 0,
        },
        "ts_creation": if with_timestamps { json!(data.ts_creation) } else { json!("<TS>") },
        "ts_lastsave": if with_timestamps { json!(data.ts_last_save) } else { json!("<TS>") },
    })
}

#[allow(clippy::too_many_arguments)]
fn loaded_image_json(
    node_id: i64,
    offset: i64,
    justification: &str,
    anchor: &str,
    blob: &[u8],
    filename: &str,
    link: &str,
    time: Option<i64>,
    with_timestamps: bool,
) -> Value {
    let (png_sha256, png_byte_len) = if blob.is_empty() {
        (String::new(), 0)
    } else {
        (sha256_bytes(blob), blob.len())
    };
    json!({
        "node_id": node_id,
        "offset": offset,
        "justification": justification,
        "anchor": anchor,
        "png_sha256": png_sha256,
        "png_byte_len": png_byte_len,
        "filename": filename,
        "link": link,
        "time": if with_timestamps { json!(time.unwrap_or(0)) } else { json!("<TS>") },
    })
}

fn sort_anchor_entries(entries: &mut [(i64, i64, Value)]) {
    entries.sort_by(|left, right| {
        (
            left.0,
            left.1,
            serde_json::to_string(&left.2).unwrap_or_default(),
        )
            .cmp(&(
                right.0,
                right.1,
                serde_json::to_string(&right.2).unwrap_or_default(),
            ))
    });
}

// ---------------------------------------------------------------------------
// Truth side: independent XML parser and canonical projection.
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
struct TruthNode {
    name: String,
    attrs: Vec<(String, String)>,
    children: Vec<TruthChild>,
    raw_xml: Option<String>,
}

#[derive(Debug, Clone)]
enum TruthChild {
    Element(TruthNode),
    Text(String),
}

impl TruthNode {
    fn attr(&self, name: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }

    fn elements(&self) -> impl Iterator<Item = &TruthNode> {
        self.children.iter().filter_map(|child| match child {
            TruthChild::Element(element) => Some(element),
            TruthChild::Text(_) => None,
        })
    }

    fn text_content(&self) -> String {
        let mut out = String::new();
        for child in &self.children {
            if let TruthChild::Text(text) = child {
                out.push_str(text);
            }
        }
        out
    }
}

#[derive(Debug)]
struct TruthFrame {
    start: usize,
    node: TruthNode,
}

fn parse_truth_xml(source: &str) -> Result<TruthNode, String> {
    let mut reader = Reader::from_str(source);
    reader.config_mut().trim_text(false);
    let mut stack: Vec<TruthFrame> = Vec::new();
    let mut root: Option<TruthNode> = None;
    loop {
        let before = reader.buffer_position() as usize;
        let event = reader
            .read_event()
            .map_err(|err| format!("XML error at byte {before}: {err}"))?;
        let after = reader.buffer_position() as usize;
        match event {
            Event::Start(start) => {
                stack.push(TruthFrame {
                    start: before,
                    node: truth_start(&start)?,
                });
            }
            Event::Empty(start) => {
                let mut node = truth_start(&start)?;
                if node.name == "table" {
                    node.raw_xml = Some(source[before..after].to_owned());
                }
                truth_append_element(&mut stack, &mut root, node)?;
            }
            Event::End(end) => {
                let name = end.name().into_inner().to_owned();
                let mut frame = stack
                    .pop()
                    .ok_or_else(|| format!("unexpected closing tag </{name}>"))?;
                if frame.node.name != name {
                    return Err(format!(
                        "mismatched closing tag </{name}> for <{}>",
                        frame.node.name
                    ));
                }
                if name == "table" {
                    frame.node.raw_xml = Some(source[frame.start..after].to_owned());
                }
                truth_append_element(&mut stack, &mut root, frame.node)?;
            }
            Event::Text(text) => {
                let decoded = text.xml10_content();
                truth_append_text(&mut stack, &mut root, decoded.as_ref())?;
            }
            Event::CData(data) => {
                let decoded = data.xml10_content();
                truth_append_text(&mut stack, &mut root, decoded.as_ref())?;
            }
            Event::GeneralRef(reference) => {
                let resolved = reference
                    .resolve_char_ref()
                    .map_err(|err| format!("bad char reference: {err}"))?;
                let text = if let Some(ch) = resolved {
                    ch.to_string()
                } else {
                    match reference.as_ref() {
                        "lt" => "<".to_owned(),
                        "gt" => ">".to_owned(),
                        "amp" => "&".to_owned(),
                        "quot" => "\"".to_owned(),
                        "apos" => "'".to_owned(),
                        other => return Err(format!("unsupported entity &{other};")),
                    }
                };
                truth_append_text(&mut stack, &mut root, &text)?;
            }
            Event::Decl(_) | Event::Comment(_) | Event::PI(_) | Event::DocType(_) => {}
            Event::Eof => break,
        }
    }
    if !stack.is_empty() {
        return Err("unclosed XML elements".to_owned());
    }
    let root = root.ok_or_else(|| "document has no root".to_owned())?;
    if root.name != "cherrytree" {
        return Err(format!("invalid root <{}>", root.name));
    }
    Ok(root)
}

fn truth_start(start: &BytesStart<'_>) -> Result<TruthNode, String> {
    let mut attrs = Vec::new();
    for attribute in start.attributes() {
        let attribute = attribute.map_err(|err| format!("bad attribute: {err}"))?;
        let key = attribute.key.into_inner().to_owned();
        let value = attribute
            .normalized_value(XmlVersion::Implicit1_0)
            .map_err(|err| format!("bad attribute {key}: {err}"))?
            .into_owned();
        attrs.push((key, value));
    }
    Ok(TruthNode {
        name: start.name().into_inner().to_owned(),
        attrs,
        children: Vec::new(),
        raw_xml: None,
    })
}

fn truth_append_element(
    stack: &mut [TruthFrame],
    root: &mut Option<TruthNode>,
    node: TruthNode,
) -> Result<(), String> {
    if let Some(parent) = stack.last_mut() {
        parent.node.children.push(TruthChild::Element(node));
    } else if root.is_some() {
        return Err("multiple root elements".to_owned());
    } else {
        *root = Some(node);
    }
    Ok(())
}

fn truth_append_text(
    stack: &mut [TruthFrame],
    root: &mut Option<TruthNode>,
    text: &str,
) -> Result<(), String> {
    if let Some(parent) = stack.last_mut() {
        if let Some(TruthChild::Text(last)) = parent.node.children.last_mut() {
            last.push_str(text);
        } else if !text.is_empty() {
            parent.node.children.push(TruthChild::Text(text.to_owned()));
        }
    } else if !text.trim().is_empty() && root.is_some() {
        return Err("text outside root element".to_owned());
    }
    Ok(())
}

fn truth_canonical_document(source: &str, with_timestamps: bool) -> Result<Value, String> {
    let root = parse_truth_xml(source)?;
    let mut nodes = Vec::new();
    let mut codeboxes = Vec::new();
    let mut grids = Vec::new();
    let mut images = Vec::new();
    let mut children = Vec::new();

    let mut stack: Vec<(&TruthNode, i64, i64)> = Vec::new();
    let top_nodes = root
        .elements()
        .filter(|element| element.name == "node")
        .collect::<Vec<_>>();
    for (index, node) in top_nodes.iter().enumerate().rev() {
        stack.push((node, 0, i64::try_from(index + 1).unwrap_or(i64::MAX)));
    }

    while let Some((element, father_id, sequence)) = stack.pop() {
        let node_id = parse_i64_opt(element.attr("unique_id").unwrap_or("")).unwrap_or(0);
        let master_id = parse_i64_opt(element.attr("master_id").unwrap_or(""))
            .filter(|id| *id > 0)
            .unwrap_or(0);
        children.push((
            father_id,
            sequence,
            node_id,
            json!({
                "node_id": node_id,
                "father_id": father_id,
                "sequence": sequence,
                "master_id": master_id,
            }),
        ));

        let child_nodes = element
            .elements()
            .filter(|child| child.name == "node")
            .collect::<Vec<_>>();
        if master_id == 0 {
            let mut text = String::new();
            let mut has_codebox = false;
            let mut has_table = false;
            let mut has_image = false;
            let mut anchor_count = 0usize;
            let mut text_chars = 0usize;
            for slot in element.elements() {
                match slot.name.as_str() {
                    "rich_text" => {
                        let slot_text = slot.text_content();
                        if slot_text.is_empty() {
                            continue;
                        }
                        text.push_str(&slot_text);
                        text_chars += slot_text.chars().count();
                    }
                    "codebox" => {
                        let offset = truth_offset(slot, text_chars, anchor_count);
                        anchor_count += 1;
                        has_codebox = true;
                        codeboxes.push((
                            node_id,
                            offset as i64,
                            json!({
                                "node_id": node_id,
                                "offset": offset as i64,
                                "justification": truth_justification(slot),
                                "txt": slot.text_content(),
                                "syntax": truth_codebox_syntax(slot),
                                "width": truth_positive_dimension(slot.attr("frame_width"), DEFAULT_CODEBOX_WIDTH),
                                "height": truth_positive_dimension(slot.attr("frame_height"), DEFAULT_CODEBOX_HEIGHT),
                                "is_width_pix": truth_bool(slot, "width_in_pixels"),
                                "do_highl_bra": truth_bool(slot, "highlight_brackets"),
                                "do_show_linenum": truth_bool(slot, "show_line_numbers"),
                            }),
                        ));
                    }
                    "table" => {
                        let offset = truth_offset(slot, text_chars, anchor_count);
                        anchor_count += 1;
                        has_table = true;
                        let col_max =
                            truth_positive_dimension(slot.attr("col_max"), DEFAULT_TABLE_COL_WIDTH);
                        let col_min = match parse_i64_opt(slot.attr("col_min").unwrap_or("")) {
                            Some(value) if value > 0 => i32::try_from(value).unwrap_or(col_max),
                            _ => col_max,
                        };
                        grids.push((
                            node_id,
                            offset as i64,
                            json!({
                                "node_id": node_id,
                                "offset": offset as i64,
                                "justification": truth_justification(slot),
                                "txt": slot.raw_xml.clone().unwrap_or_default(),
                                "col_min": col_min,
                                "col_max": col_max,
                                "is_light": truth_bool(slot, "is_light"),
                            }),
                        ));
                    }
                    "encoded_png" => {
                        let offset = truth_offset(slot, text_chars, anchor_count);
                        anchor_count += 1;
                        has_image = true;
                        images.push((
                            node_id,
                            offset as i64,
                            truth_image_json(node_id, offset, slot, with_timestamps)?,
                        ));
                    }
                    _ => {}
                }
            }
            let is_ro = truth_is_ro(element);
            let is_richtxt = truth_is_richtxt_json(element);
            nodes.push((
                node_id,
                json!({
                    "node_id": node_id,
                    "name": element.attr("name").unwrap_or(""),
                    "txt": text,
                    "syntax": match element.attr("prog_lang") {
                        Some(value) if !value.is_empty() => value,
                        _ => RICH_TEXT_SYNTAX,
                    },
                    "tags": element.attr("tags").unwrap_or(""),
                    "is_ro": {
                        "raw": is_ro,
                        "custom_icon_id": (is_ro >> 1) & 0xFFFF_FFFF,
                        "is_readonly": truth_bool(element, "readonly"),
                    },
                    "is_richtxt": is_richtxt,
                    "has_codebox": has_codebox,
                    "has_table": has_table,
                    "has_image": has_image,
                    "level": {
                        "raw": truth_level(element),
                        "exclude_child_from_search": truth_bool(element, "nosearch_ch"),
                        "exclude_me_from_search": truth_bool(element, "nosearch_me"),
                    },
                    "ts_creation": if with_timestamps {
                        json!(parse_gint64(element.attr("ts_creation").unwrap_or("")))
                    } else {
                        json!("<TS>")
                    },
                    "ts_lastsave": if with_timestamps {
                        json!(parse_gint64(element.attr("ts_lastsave").unwrap_or("")))
                    } else {
                        json!("<TS>")
                    },
                }),
            ));
        }

        for (index, child) in child_nodes.iter().enumerate().rev() {
            stack.push((child, node_id, i64::try_from(index + 1).unwrap_or(i64::MAX)));
        }
    }

    let mut bookmarks = Vec::new();
    let mut seen_bookmarks = HashSet::new();
    for element in root
        .elements()
        .filter(|element| element.name == "bookmarks")
    {
        for token in element.attr("list").unwrap_or("").split(',') {
            let Some(node_id) = parse_i64_opt(token) else {
                continue;
            };
            if node_id <= 0 || !seen_bookmarks.insert(node_id) {
                continue;
            }
            let sequence = i64::try_from(bookmarks.len() + 1).unwrap_or(i64::MAX);
            bookmarks.push((
                node_id,
                sequence,
                json!({"node_id": node_id, "sequence": sequence}),
            ));
        }
    }

    nodes.sort_by_key(|(node_id, _)| *node_id);
    sort_anchor_entries(&mut codeboxes);
    sort_anchor_entries(&mut grids);
    sort_anchor_entries(&mut images);
    children.sort_by_key(|(father, sequence, node, _)| (*father, *sequence, *node));
    bookmarks.sort_by_key(|(node_id, sequence, _)| (*node_id, *sequence));

    Ok(json!({
        "storage_kind": "ctd",
        "nodes": nodes.into_iter().map(|(_, value)| value).collect::<Vec<_>>(),
        "codeboxes": codeboxes.into_iter().map(|(_, _, value)| value).collect::<Vec<_>>(),
        "grids": grids.into_iter().map(|(_, _, value)| value).collect::<Vec<_>>(),
        "images": images.into_iter().map(|(_, _, value)| value).collect::<Vec<_>>(),
        "children": children.into_iter().map(|(_, _, _, value)| value).collect::<Vec<_>>(),
        "bookmarks": bookmarks.into_iter().map(|(_, _, value)| value).collect::<Vec<_>>(),
    }))
}

fn truth_image_json(
    node_id: i64,
    offset: usize,
    element: &TruthNode,
    with_timestamps: bool,
) -> Result<Value, String> {
    let justification = truth_justification(element);
    let anchor = element.attr("anchor").unwrap_or("");
    let mut blob = Vec::new();
    let mut filename = String::new();
    let mut link = String::new();
    let mut time = 0i64;
    if !anchor.is_empty() {
        if is_header_anchor_name(anchor) && element.attr("state") == Some("coll") {
            link = "state:coll".to_owned();
        }
    } else {
        let raw_filename = element.attr("filename").unwrap_or("");
        let text = element.text_content();
        if raw_filename == LATEX_SPECIAL_FILENAME {
            filename = raw_filename.to_owned();
            blob = text.into_bytes();
        } else if !raw_filename.is_empty() {
            filename = raw_filename.to_owned();
            blob = decode_base64(&text)?;
            time = parse_i64_opt(element.attr("time").unwrap_or("")).unwrap_or(0);
        } else {
            filename.clear();
            blob = decode_base64(&text)?;
            link = element.attr("link").unwrap_or("").to_owned();
        }
    }
    let (png_sha256, png_byte_len) = if blob.is_empty() {
        (String::new(), 0)
    } else {
        (sha256_bytes(&blob), blob.len())
    };
    Ok(json!({
        "node_id": node_id,
        "offset": offset as i64,
        "justification": justification,
        "anchor": anchor,
        "png_sha256": png_sha256,
        "png_byte_len": png_byte_len,
        "filename": filename,
        "link": link,
        "time": if with_timestamps { json!(time) } else { json!("<TS>") },
    }))
}

fn truth_is_ro(element: &TruthNode) -> i64 {
    let icon = parse_gint64(element.attr("custom_icon_id").unwrap_or("")) as u32;
    ((i64::from(icon) << 1) | i64::from(truth_bool(element, "readonly"))) & i64::MAX
}

fn truth_is_richtxt_json(element: &TruthNode) -> Value {
    let syntax = match element.attr("prog_lang") {
        Some(value) if !value.is_empty() => value,
        _ => RICH_TEXT_SYNTAX,
    };
    let is_rich = syntax == RICH_TEXT_SYNTAX;
    let is_bold = truth_bool(element, "is_bold");
    let is_italic = truth_bool(element, "is_italic");
    let is_underline = truth_bool(element, "is_underline");
    let is_strike = truth_bool(element, "is_strikethrough");
    let foreground = element
        .attr("foreground")
        .filter(|value| !value.is_empty())
        .map(truth_rgb24_any);
    let mut raw: u32 = 0;
    if is_rich {
        raw |= 1;
    }
    if is_bold {
        raw |= 1 << 1;
    }
    if let Some(rgb) = foreground {
        raw |= 1 << 2;
        raw |= (rgb.value() & 0x00FF_FFFF) << 3;
    }
    if is_italic {
        raw |= 1 << 27;
    }
    if is_underline {
        raw |= 1 << 28;
    }
    if is_strike {
        raw |= 1 << 29;
    }
    let raw = i64::from(raw);
    json!({
        "raw": raw,
        "is_bold": ((raw >> 1) & 1) != 0,
        "is_italic": ((raw >> 27) & 1) != 0,
        "is_underline": ((raw >> 28) & 1) != 0,
        "is_strike": ((raw >> 29) & 1) != 0,
        "foreground_set": ((raw >> 2) & 1) != 0,
        "foreground_rgb24": (raw >> 3) & 0x00FF_FFFF,
        "is_rich": (raw & 1) != 0,
    })
}

fn truth_level(element: &TruthNode) -> i64 {
    i64::from(truth_bool(element, "nosearch_me"))
        | (i64::from(truth_bool(element, "nosearch_ch")) << 1)
}

fn truth_offset(element: &TruthNode, text_chars: usize, prior_anchors: usize) -> usize {
    let default_buffer = text_chars.saturating_add(prior_anchors) as i64;
    let raw = parse_i64_opt(element.attr("char_offset").unwrap_or("")).unwrap_or(default_buffer);
    let raw = if raw <= 0 { 0 } else { raw as usize };
    raw.saturating_sub(prior_anchors)
}

fn truth_justification(element: &TruthNode) -> &'static str {
    Justification::parse(element.attr("justification").unwrap_or(""))
        .unwrap_or(Justification::Left)
        .as_str()
}

fn truth_codebox_syntax(element: &TruthNode) -> &str {
    match element.attr("syntax_highlighting") {
        Some(value) if !value.is_empty() => value,
        _ => PLAIN_TEXT_SYNTAX,
    }
}

fn truth_positive_dimension(raw: Option<&str>, default: i32) -> i32 {
    match raw.and_then(parse_i64_opt) {
        Some(value) => i32::try_from(value)
            .ok()
            .filter(|value| *value > 0)
            .unwrap_or(default),
        None => default,
    }
}

fn truth_bool(element: &TruthNode, name: &str) -> bool {
    element
        .attr(name)
        .is_some_and(|value| value.eq_ignore_ascii_case("true") || value == "1")
}

fn decode_base64(text: &str) -> Result<Vec<u8>, String> {
    let cleaned = text
        .chars()
        .filter(|ch| !ch.is_ascii_whitespace())
        .collect::<String>();
    if cleaned.is_empty() {
        return Ok(Vec::new());
    }
    BASE64_STANDARD
        .decode(cleaned.as_bytes())
        .map_err(|err| format!("invalid base64: {err}"))
}

fn parse_gint64(raw: &str) -> i64 {
    parse_i64_prefix_opt(raw, raw.contains("0x")).unwrap_or(0)
}

fn parse_i64_opt(raw: &str) -> Option<i64> {
    parse_i64_prefix_opt(raw, false)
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

fn truth_rgb24_any(raw: &str) -> Rgb24 {
    let scan = raw.strip_prefix('#').unwrap_or(raw);
    let value = match scan.len() {
        12 => match (
            u32::from_str_radix(&scan[0..4], 16),
            u32::from_str_radix(&scan[4..8], 16),
            u32::from_str_radix(&scan[8..12], 16),
        ) {
            (Ok(r), Ok(g), Ok(b)) => ((r >> 8) << 16) | ((g >> 8) << 8) | (b >> 8),
            _ => 0,
        },
        6 => u32::from_str_radix(scan, 16).unwrap_or(0) & 0x00FF_FFFF,
        3 => {
            let mut out = 0u32;
            let mut ok = true;
            for byte in scan.bytes() {
                let Some(digit) = (byte as char).to_digit(16) else {
                    ok = false;
                    break;
                };
                out = (out << 4) | digit;
            }
            if ok {
                let r = ((out >> 8) & 0xF) * 0x11;
                let g = ((out >> 4) & 0xF) * 0x11;
                let b = (out & 0xF) * 0x11;
                (r << 16) | (g << 8) | b
            } else {
                0
            }
        }
        _ => 0,
    };
    Rgb24::from_masked(value)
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
    use crate::resolve_fixture;
    use ct_core::{AnchorKind, StorageKind};

    #[test]
    fn ctd_compare_fixtures_zero_diff() {
        for fixture in [
            "test_документ.ctd",
            "test_pdf_unicode_link.ctd",
            "MULTI_NODE_TEST_FIXTURE.ctd",
        ] {
            let report = super::super::compare::compare_fixture(fixture, false)
                .expect("ctd compare succeeds");
            assert_eq!(report.storage_kind, "ctd");
            assert!(report.exact, "{fixture} must match XML truth");
            assert_eq!(report.difference_count, 0, "{fixture}");
            assert!(report.differences.is_empty(), "{fixture}");
        }
    }

    #[test]
    fn ctd_compare_with_timestamps_zero_diff() {
        for fixture in ["test_документ.ctd", "MULTI_NODE_TEST_FIXTURE.ctd"] {
            let report = super::super::compare::compare_fixture(fixture, true)
                .expect("ctd compare succeeds");
            assert!(report.exact, "{fixture} with timestamps");
            assert_eq!(report.difference_count, 0, "{fixture}");
        }
    }

    #[test]
    fn ctd_loaded_and_truth_are_independent_sources() {
        let loaded = load_ctd(resolve_fixture("test_документ.ctd")).expect("fixture loads");
        assert_eq!(loaded.document.storage_kind, Some(StorageKind::Ctd));
        let node = loaded.document.node(NodeId::new(5)).expect("node 5");
        assert_eq!(node.content.anchors[0].kind(), AnchorKind::CodeBox);
        assert_eq!(node.content.anchors[0].char_offset(), 28);
        let report = super::super::compare::compare_fixture("test_документ.ctd", false)
            .expect("compare succeeds");
        assert!(report.exact);
    }
}

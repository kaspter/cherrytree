//! `.ctd` 比对：加载侧 `load_ctd` 经共享 Document 投影；真值侧独立 quick-xml DOM。
//!
//! 真值侧不复用 `ct-storage::ctd` 的模型投影：自己做事件 DOM 解析、属性解码、
//! 节点树 / 锚点 / 书签 / 原文字节独立收集，再投影为统一 canonical JSON。

use std::collections::HashSet;
use std::path::Path;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use ct_core::{
    Block, FontFamily, Justification, PLAIN_TEXT_SYNTAX, RICH_TEXT_SYNTAX, Rgb24, SpanStyle,
    TextScale, TextSpan, Weight,
};
use ct_storage::ctd::load_ctd;
use quick_xml::XmlVersion;
use quick_xml::events::{BytesStart, Event};
use quick_xml::reader::Reader;
use serde_json::{Value, json};

use crate::compare::{CompareReport, diff_values};
use crate::unify::project_document;

const DEFAULT_CODEBOX_WIDTH: i32 = 500;
const DEFAULT_CODEBOX_HEIGHT: i32 = 100;
const DEFAULT_TABLE_COL_WIDTH: i32 = 60;

/// Compare one `.ctd` fixture: independent XML truth vs loaded model projection.
pub(crate) fn compare_ctd_fixture(
    fixture: &str,
    path: &Path,
    with_timestamps: bool,
) -> Result<CompareReport, String> {
    let loaded = load_ctd(path).map_err(|err| format!("cannot load {fixture}: {err}"))?;
    let source = std::fs::read_to_string(path)
        .map_err(|err| format!("cannot read XML truth for {fixture}: {err}"))?;
    let truth_doc = truth_document_from_source(&source, with_timestamps, "ctd")
        .map_err(|err| format!("cannot build XML truth for {fixture}: {err}"))?;
    let loaded_doc = project_document(&loaded.document, "ctd", with_timestamps);
    compare_reports(fixture, "ctd", &truth_doc, &loaded_doc)
}

/// 从已解密的内层 XML 字节构建真值 document（供 `.ctz` 复用）。
pub(crate) fn truth_document_from_bytes(
    bytes: &[u8],
    with_timestamps: bool,
    storage_kind: &str,
) -> Result<Value, String> {
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    let source =
        std::str::from_utf8(bytes).map_err(|err| format!("inner XML is not valid UTF-8: {err}"))?;
    truth_document_from_source(source, with_timestamps, storage_kind)
}

/// 从 XML 文本构建独立真值 document。
pub(crate) fn truth_document_from_source(
    source: &str,
    with_timestamps: bool,
    storage_kind: &str,
) -> Result<Value, String> {
    truth_canonical_document(source, with_timestamps, storage_kind)
}

/// 单个真值节点的投影结果（节点 JSON 与锚定对象列表）。
pub(crate) struct TruthNodeProjection {
    /// 节点 canonical JSON 条目（`nodes` 数组元素）。
    pub(crate) node: Value,
    /// 节点内 codebox 锚点 `(node_id, offset, JSON)`。
    pub(crate) codeboxes: Vec<(i64, i64, Value)>,
    /// 节点内表格锚点 `(node_id, offset, JSON)`。
    pub(crate) grids: Vec<(i64, i64, Value)>,
    /// 节点内图像 / 附件锚点 `(node_id, offset, JSON)`。
    pub(crate) images: Vec<(i64, i64, Value)>,
}

/// 投影单个 `<node>` 真值元素为节点 JSON 与锚定对象。
///
/// `node_dir` 为多文件存储的节点目录（用于按 `sha256sum` 读外部 blob）；
/// 单文件 XML 真值传 `None`，blob 一律取节点内联 base64 文本。
pub(crate) fn truth_project_node(
    element: &TruthNode,
    node_id: i64,
    with_timestamps: bool,
    node_dir: Option<&Path>,
) -> Result<TruthNodeProjection, String> {
    let mut text = String::new();
    let mut has_codebox = false;
    let mut has_table = false;
    let mut has_image = false;
    let mut anchor_count = 0usize;
    let mut text_chars = 0usize;
    let mut codeboxes = Vec::new();
    let mut grids = Vec::new();
    let mut images = Vec::new();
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
                    truth_image_json(node_id, offset, slot, with_timestamps, node_dir)?,
                ));
            }
            _ => {}
        }
    }
    let is_ro = truth_is_ro(element);
    let node = json!({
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
        "is_richtxt": truth_is_richtxt_json(element),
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
        "blocks": truth_blocks(element),
    });
    Ok(TruthNodeProjection {
        node,
        codeboxes,
        grids,
        images,
    })
}

fn compare_reports(
    fixture: &str,
    storage_kind: &str,
    truth: &Value,
    loaded: &Value,
) -> Result<CompareReport, String> {
    let mut differences = Vec::new();
    diff_values("", truth, loaded, &mut differences);
    let exact = differences.is_empty();
    Ok(CompareReport {
        fixture: fixture.to_owned(),
        storage_kind: storage_kind.to_owned(),
        exact,
        difference_count: differences.len(),
        differences,
        error: None,
    })
}

// ---------------------------------------------------------------------------
// 真值侧：独立 XML DOM 解析。
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub(crate) struct TruthNode {
    pub(crate) name: String,
    pub(crate) attrs: Vec<(String, String)>,
    pub(crate) children: Vec<TruthChild>,
    pub(crate) raw_xml: Option<String>,
}

#[derive(Debug, Clone)]
pub(crate) enum TruthChild {
    Element(TruthNode),
    Text(String),
}

impl TruthNode {
    pub(crate) fn attr(&self, name: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }

    pub(crate) fn elements(&self) -> impl Iterator<Item = &TruthNode> {
        self.children.iter().filter_map(|child| match child {
            TruthChild::Element(element) => Some(element),
            TruthChild::Text(_) => None,
        })
    }

    pub(crate) fn text_content(&self) -> String {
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

pub(crate) fn parse_truth_xml(source: &str) -> Result<TruthNode, String> {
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

fn truth_canonical_document(
    source: &str,
    with_timestamps: bool,
    storage_kind: &str,
) -> Result<Value, String> {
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
            let projection = truth_project_node(element, node_id, with_timestamps, None)?;
            nodes.push((node_id, projection.node));
            codeboxes.extend(projection.codeboxes);
            grids.extend(projection.grids);
            images.extend(projection.images);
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
    sort_anchored(&mut codeboxes);
    sort_anchored(&mut grids);
    sort_anchored(&mut images);
    children.sort_by_key(|(father, sequence, node, _)| (*father, *sequence, *node));
    bookmarks.sort_by_key(|(node_id, sequence, _)| (*node_id, *sequence));

    Ok(json!({
        "storage_kind": storage_kind,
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
    node_dir: Option<&Path>,
) -> Result<Value, String> {
    let justification = truth_justification(element);
    let anchor = element.attr("anchor").unwrap_or("");
    let external_blob = match element
        .attr("sha256sum")
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        Some(hash) => Some(read_external_blob(node_dir, node_id, hash)?),
        None => None,
    };
    let (kind, state, filename, link, blob, time) = if !anchor.is_empty() {
        let collapsed = element.attr("state") == Some("coll");
        (
            "anchor",
            crate::unify::anchor_state(anchor, collapsed),
            String::new(),
            String::new(),
            Vec::new(),
            None,
        )
    } else {
        let raw_filename = element.attr("filename").unwrap_or("");
        let text = element.text_content();
        if raw_filename == LATEX_SPECIAL_FILENAME {
            (
                "latex",
                "none",
                LATEX_SPECIAL_FILENAME.to_owned(),
                String::new(),
                text.into_bytes(),
                None,
            )
        } else if !raw_filename.is_empty() {
            let decoded = match external_blob {
                Some(blob) => blob,
                None => decode_base64(&text)?,
            };
            let time = parse_i64_opt(element.attr("time").unwrap_or(""));
            (
                "embfile",
                "none",
                raw_filename.to_owned(),
                String::new(),
                decoded,
                time,
            )
        } else {
            let decoded = match external_blob {
                Some(blob) => blob,
                None => decode_base64(&text)?,
            };
            let link = element.attr("link").unwrap_or("").to_owned();
            ("png", "none", String::new(), link, decoded, None)
        }
    };
    let (blob_sha256, blob_len) = if blob.is_empty() {
        (String::new(), 0)
    } else {
        (crate::sha256_bytes(&blob), blob.len())
    };
    Ok(json!({
        "node_id": node_id,
        "offset": offset as i64,
        "justification": justification,
        "kind": kind,
        "anchor": anchor,
        "state": state,
        "filename": filename,
        "link": link,
        "blob_sha256": blob_sha256,
        "blob_len": blob_len,
        "time": crate::unify::timestamp_json(time.unwrap_or(0), with_timestamps),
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

fn truth_non_empty(element: &TruthNode, name: &str) -> Option<String> {
    element
        .attr(name)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
}

/// 真值侧独立解析节点 rich_text 槽为 blocks/spans（不复用 ct-storage 投影）。
fn truth_blocks(element: &TruthNode) -> Value {
    let mut blocks: Vec<Block> = Vec::new();
    let mut spans: Vec<TextSpan> = Vec::new();
    let mut justification: Option<Justification> = None;
    for slot in element.elements().filter(|e| e.name == "rich_text") {
        let text = slot.text_content();
        if text.is_empty() {
            continue;
        }
        let style = truth_slot_style(slot);
        let slot_justification = slot.attr("justification").and_then(Justification::parse);
        for segment in text.split_inclusive('\n') {
            if justification.is_none() {
                justification = slot_justification;
            }
            spans.push(TextSpan::new(segment, style.clone()));
            if segment.ends_with('\n') {
                truth_finish_block(&mut blocks, &mut spans, &mut justification);
            }
        }
    }
    truth_finish_block(&mut blocks, &mut spans, &mut justification);
    crate::unify::blocks_slice_json(&blocks)
}

fn truth_slot_style(slot: &TruthNode) -> SpanStyle {
    let weight = slot
        .attr("weight")
        .filter(|value| *value == "heavy")
        .map(|_| Weight::Heavy);
    let italic = slot.attr("style") == Some("italic");
    let underline = slot.attr("underline") == Some("single");
    let strikethrough = truth_bool(slot, "strikethrough");
    let scale = slot.attr("scale").and_then(TextScale::parse);
    let indent = slot
        .attr("indent")
        .and_then(parse_i64_opt)
        .and_then(|value| u32::try_from(value).ok());
    let family = slot.attr("family").and_then(FontFamily::parse);
    SpanStyle {
        weight,
        italic,
        underline,
        strikethrough,
        scale,
        indent,
        family,
        foreground: truth_non_empty(slot, "foreground"),
        background: truth_non_empty(slot, "background"),
        invisible: truth_bool(slot, "invisible"),
        link: truth_non_empty(slot, "link"),
    }
}

fn truth_finish_block(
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

/// 按 `sha256sum` 在多文件节点目录读取外部 blob（哈希同名或 `哈希.<ext>`）。
fn read_external_blob(
    node_dir: Option<&Path>,
    node_id: i64,
    hash: &str,
) -> Result<Vec<u8>, String> {
    let Some(dir) = node_dir else {
        return Err(format!(
            "external sha256 blob for node {node_id} without node directory"
        ));
    };
    if hash.len() != 64 || !hash.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(format!("invalid sha256 '{hash}' for node {node_id}"));
    }
    let entries = std::fs::read_dir(dir).map_err(|err| format!("cannot read {dir:?}: {err}"))?;
    for entry in entries {
        let entry = entry.map_err(|err| err.to_string())?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let is_exact_or_ext = name == hash
            || (name.len() > hash.len()
                && name.starts_with(hash)
                && name.as_bytes()[hash.len()] == b'.');
        if !is_exact_or_ext {
            continue;
        }
        let file_type = entry.file_type().map_err(|err| err.to_string())?;
        if file_type.is_symlink() || !file_type.is_file() {
            continue;
        }
        return std::fs::read(entry.path())
            .map_err(|err| format!("cannot read blob {name}: {err}"));
    }
    Err(format!(
        "missing blob sha256 {hash} for node {node_id} in {dir:?}"
    ))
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

pub(crate) fn parse_i64_opt(raw: &str) -> Option<i64> {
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

fn sort_anchored(entries: &mut [(i64, i64, Value)]) {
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

const LATEX_SPECIAL_FILENAME: &str = "__ct_special.tex";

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
        let node = loaded
            .document
            .node(ct_core::NodeId::new(5))
            .expect("node 5");
        assert_eq!(node.content.anchors[0].kind(), AnchorKind::CodeBox);
        assert_eq!(node.content.anchors[0].char_offset(), 28);
        let report = super::super::compare::compare_fixture("test_документ.ctd", false)
            .expect("compare succeeds");
        assert!(report.exact);
    }
}

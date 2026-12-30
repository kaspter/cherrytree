//! Reverse mapping: gpui-rich [`Document`] → core [`NodeContent`].
//!
//! Spec: `docs/rust/spec/editor-bridge.md` §4. Unknown kinds, variants and
//! malformed encodings degrade to skipped elements instead of panicking.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use ct_core::{
    AnchoredObject, Block, CodeBox, EmbeddedFile, FontFamily, ImageAnchor, ImageLatex, ImagePng,
    Justification, NodeContent, SpanStyle, Table, TextScale, TextSpan, Weight,
};
use gpui_rich::model::block::{BlockKind, ColumnSpec, ListKind, TableBlock, block_kinds};
use gpui_rich::model::inline::InlineObject;
use gpui_rich::model::style::{BlockStyle, FontWeight};

use super::{
    BASE_FONT_PT, INDENT_PT_PER_LEVEL, KIND_EMB_FILE, KIND_LATEX, SMALL_PT_TOLERANCE, SMALL_SCALE,
    decode_anchor_label, decode_emb_file, justification_of,
};
use crate::render::table_grid::serialize_table;

const OBJECT_SENTINEL: char = '\u{FFFC}';

/// Reconstruct core node content from a gpui-rich document snapshot.
#[must_use]
pub fn rich_to_core(document: &gpui_rich::model::block::Document) -> NodeContent {
    let mut blocks = Vec::new();
    let mut anchors = Vec::new();
    let mut cursor = 0usize;
    // Running ordered-list numbering per indent level, mirroring the upstream
    // level stack (`renumber`). Explicit sequence numbers and restarts are not
    // carried by the rich list-item metadata and are rebuilt 1..n here.
    let mut num_stack: Vec<(u32, i32)> = Vec::new();

    for node in document.blocks() {
        match node.kind() {
            BlockKind::Text { kind, content, .. } => {
                let kind = kind.as_ref();
                match kind {
                    k if k == block_kinds::CODE_BLOCK => {
                        num_stack.clear();
                        anchors.push(build_codebox(node, content, cursor));
                    }
                    KIND_LATEX => {
                        num_stack.clear();
                        anchors.push(build_latex(content, node.style(), cursor));
                    }
                    KIND_EMB_FILE => {
                        num_stack.clear();
                        if let Some(object) = build_emb_file(content, node.style(), cursor) {
                            anchors.push(object);
                        }
                    }
                    k if k == block_kinds::LIST_ITEM => {
                        let Some(data) = node.kind().list_item_data() else {
                            num_stack.clear();
                            let (block, inline_anchors) =
                                build_block(content, node.style(), cursor);
                            cursor += block.plain_text().chars().count();
                            blocks.push(block);
                            anchors.extend(inline_anchors);
                            continue;
                        };
                        let level = data.indent_level as u32;
                        let num = match data.kind {
                            ListKind::Ordered(_) => next_ordered_number(&mut num_stack, level),
                            ListKind::Bullet | ListKind::Checklist => -1,
                        };
                        let prefix = render_list_prefix(data.kind, level, data.checked, num);
                        let (block, inline_anchors) =
                            build_list_block(content, node.style(), &prefix, cursor);
                        cursor += block.plain_text().chars().count();
                        blocks.push(block);
                        anchors.extend(inline_anchors);
                    }
                    _ => {
                        num_stack.clear();
                        let (block, inline_anchors) = build_block(content, node.style(), cursor);
                        cursor += block.plain_text().chars().count();
                        blocks.push(block);
                        anchors.extend(inline_anchors);
                    }
                }
            }
            BlockKind::Grid { table, .. } => {
                num_stack.clear();
                if let Some(object) = build_table(table, cursor) {
                    anchors.push(object);
                }
            }
            other => {
                tracing::debug!("bridge: skipping unsupported block kind: {other:?}");
            }
        }
    }

    NodeContent { blocks, anchors }
}

/// Rebuild one paragraph block and its inline anchors.
fn build_block(
    content: &gpui_rich::model::inline::InlineContent,
    style: &BlockStyle,
    cursor: usize,
) -> (Block, Vec<AnchoredObject>) {
    let heading = heading_level(style);
    let indent = indent_level(style);
    let justification = justification_of(style.align);

    let mut spans = Vec::new();
    for span in &content.spans {
        let text = &content.text
            [span.range.start.min(content.text.len())..span.range.end.min(content.text.len())];
        let text = text.replace(OBJECT_SENTINEL, "");
        if text.is_empty() {
            continue;
        }
        let mut span_style = map_style(&span.style, heading, indent);
        span_style.link = span.style.link.as_ref().map(|link| link.href.clone());
        spans.push(TextSpan::new(text, span_style));
    }

    let inline_anchors = build_inline_anchors(content, cursor);
    (Block::new(Some(justification), spans), inline_anchors)
}

/// Rebuild one list item as a core block whose line-head prefix encodes the
/// rich metadata: level spaces + canonical marker. The rich content text
/// already has the prefix stripped by the forward bridge (or is a bare text
/// created by ToggleList), so only the body is mapped here.
fn build_list_block(
    content: &gpui_rich::model::inline::InlineContent,
    style: &BlockStyle,
    prefix: &str,
    cursor: usize,
) -> (Block, Vec<AnchoredObject>) {
    let heading = heading_level(style);
    let indent = indent_level(style);
    let justification = justification_of(style.align);

    let body_style = content
        .spans
        .first()
        .map(|span| map_style(&span.style, heading, indent))
        .unwrap_or_else(SpanStyle::plain);
    let mut spans = vec![TextSpan::new(prefix.to_owned(), body_style)];

    for span in &content.spans {
        let text = &content.text
            [span.range.start.min(content.text.len())..span.range.end.min(content.text.len())];
        let text = text.replace(OBJECT_SENTINEL, "");
        if text.is_empty() {
            continue;
        }
        let mut span_style = map_style(&span.style, heading, indent);
        span_style.link = span.style.link.as_ref().map(|link| link.href.clone());
        spans.push(TextSpan::new(text, span_style));
    }

    let anchor_cursor = cursor + prefix.chars().count();
    let inline_anchors = build_inline_anchors(content, anchor_cursor);
    (Block::new(Some(justification), spans), inline_anchors)
}

/// Canonical line-head prefix for a rich list item, aligned with
/// `list_edit::render_prefix`: three spaces per level, `• ` bullet,
/// `n. ` decimal marker, `☑ ` / `☐ ` checklist marker.
fn render_list_prefix(kind: ListKind, level: u32, checked: Option<bool>, num: i32) -> String {
    let spaces = "   ".repeat(level as usize);
    let marker = match kind {
        ListKind::Bullet => "• ".to_owned(),
        ListKind::Ordered(_) => format!("{num}. "),
        ListKind::Checklist => match checked {
            Some(true) => "☑ ".to_owned(),
            _ => "☐ ".to_owned(),
        },
    };
    format!("{spaces}{marker}")
}

/// Advance the running ordered-list number at `level` (per-level counter;
/// deeper levels pop back, matching the upstream level stack).
fn next_ordered_number(stack: &mut Vec<(u32, i32)>, level: u32) -> i32 {
    while let Some(&(last, _)) = stack.last() {
        if last < level {
            break;
        }
        if last == level {
            let Some(entry) = stack.last_mut() else {
                break;
            };
            entry.1 += 1;
            return entry.1;
        }
        stack.pop();
    }
    stack.push((level, 1));
    1
}

/// Rebuild inline anchors attached to a paragraph.
fn build_inline_anchors(
    content: &gpui_rich::model::inline::InlineContent,
    cursor: usize,
) -> Vec<AnchoredObject> {
    let mut anchors = Vec::new();
    for entry in &content.objects {
        let offset = cursor + prefix_scalar_len(&content.text, entry.byte_offset);
        let link = object_link(content, entry.byte_offset);
        match &entry.object {
            InlineObject::Image { asset_id, .. } => {
                if let Some(png) = build_image(asset_id.as_str()) {
                    anchors.push(AnchoredObject::ImagePng(ImagePng {
                        char_offset: offset,
                        justification: Justification::Left,
                        png,
                        link,
                    }));
                }
            }
            InlineObject::SmartChip { label, .. } => {
                if let Some((state, name)) = decode_anchor_label(label) {
                    anchors.push(AnchoredObject::ImageAnchor(ImageAnchor {
                        char_offset: offset,
                        justification: Justification::Left,
                        anchor_name: name,
                        state,
                    }));
                }
            }
            other => {
                tracing::debug!("bridge: skipping unsupported inline object: {other:?}");
            }
        }
    }
    anchors
}

fn build_image(asset: &str) -> Option<Vec<u8>> {
    let payload = asset
        .strip_prefix("data:image/png;base64,")
        .unwrap_or(asset);
    let bytes = BASE64.decode(payload.as_bytes()).ok()?;
    if bytes.is_empty() {
        return None;
    }
    Some(bytes)
}

fn build_codebox(
    node: &gpui_rich::model::block::BlockNode,
    content: &gpui_rich::model::inline::InlineContent,
    cursor: usize,
) -> AnchoredObject {
    let syntax = node
        .kind()
        .code_block_data()
        .and_then(|data| data.language.clone())
        .unwrap_or_default();
    AnchoredObject::CodeBox(CodeBox {
        char_offset: cursor,
        justification: justification_of(node.style().align),
        text: content.text.clone(),
        syntax,
        width: 0,
        height: 0,
        width_in_pixels: false,
        highlight_brackets: false,
        show_line_numbers: false,
    })
}

fn build_latex(
    content: &gpui_rich::model::inline::InlineContent,
    style: &BlockStyle,
    cursor: usize,
) -> AnchoredObject {
    AnchoredObject::ImageLatex(ImageLatex {
        char_offset: cursor,
        justification: justification_of(style.align),
        latex: content.text.clone(),
    })
}

fn build_emb_file(
    content: &gpui_rich::model::inline::InlineContent,
    style: &BlockStyle,
    cursor: usize,
) -> Option<AnchoredObject> {
    let (time, file_name, blob) = decode_emb_file(&content.text)?;
    Some(AnchoredObject::ImageEmbFile(EmbeddedFile {
        char_offset: cursor,
        justification: justification_of(style.align),
        file_name,
        blob,
        time,
    }))
}

fn build_table(table: &TableBlock, cursor: usize) -> Option<AnchoredObject> {
    let mut rows: Vec<Vec<String>> = Vec::new();
    for row in &table.rows {
        let mut cells = Vec::new();
        for cell in &row.cells {
            cells.push(cell_text(cell));
        }
        if cells.is_empty() {
            cells.push(String::new());
        }
        rows.push(cells);
    }
    if rows.is_empty() {
        return None;
    }
    let light = table.border_style.width_pt <= 0.5;
    let widths: Vec<Option<f32>> = table
        .columns
        .iter()
        .map(|spec| match spec {
            ColumnSpec::FixedPt(width) => Some(*width),
            ColumnSpec::Ratio(_) | ColumnSpec::Auto => None,
        })
        .collect();
    let text = serialize_table(&rows, &widths, light);
    let table_inner = Table {
        char_offset: cursor,
        justification: Justification::Left,
        text,
        col_min: 0,
        col_max: 0,
    };
    Some(if light {
        AnchoredObject::TableLight(table_inner)
    } else {
        AnchoredObject::TableHeavy(table_inner)
    })
}

fn cell_text(cell: &gpui_rich::model::block::TableCell) -> String {
    cell.blocks
        .iter()
        .filter_map(|block| match block.kind() {
            BlockKind::Text { content, .. } => Some(content.text.replace(OBJECT_SENTINEL, "")),
            _ => None,
        })
        .collect()
}

/// Map an inline style back to the core span style.
fn map_style(
    style: &gpui_rich::model::style::InlineStyle,
    heading: Option<TextScale>,
    indent: Option<u32>,
) -> SpanStyle {
    let mut out = SpanStyle::plain();
    if style.weight == Some(FontWeight::BOLD) {
        out.weight = Some(Weight::Heavy);
    }
    out.italic = style.italic.unwrap_or(false);
    out.underline = matches!(
        style.underline,
        Some(gpui_rich::model::style::UnderlineKind::Solid)
    );
    out.strikethrough = style.strikethrough.unwrap_or(false);
    if style.font_family.as_deref() == Some(FontFamily::Monospace.as_str()) {
        out.family = Some(FontFamily::Monospace);
    }
    if let Some(color) = style.color {
        out.foreground = Some(color_hex(color));
    }
    if let Some(color) = style.background {
        out.background = Some(color_hex(color));
    }
    out.indent = indent;
    out.scale = heading.or_else(|| match style.baseline_shift {
        Some(gpui_rich::model::style::BaselineShift::Superscript) => Some(TextScale::Sup),
        Some(gpui_rich::model::style::BaselineShift::Subscript) => Some(TextScale::Sub),
        _ => style.font_size_pt.and_then(nearest_small_scale),
    });
    out
}

fn nearest_small_scale(pt: f32) -> Option<TextScale> {
    let small_pt = BASE_FONT_PT * SMALL_SCALE;
    ((pt - small_pt).abs() <= SMALL_PT_TOLERANCE).then_some(TextScale::Small)
}

fn color_hex(color: gpui_rich::model::style::RgbaColor) -> String {
    format!("#{:02x}{:02x}{:02x}", color.r, color.g, color.b)
}

fn heading_level(style: &BlockStyle) -> Option<TextScale> {
    let id = style.named_style?;
    match id.0 {
        11 => Some(TextScale::H1),
        12 => Some(TextScale::H2),
        13 => Some(TextScale::H3),
        14 => Some(TextScale::H4),
        15 => Some(TextScale::H5),
        16 => Some(TextScale::H6),
        _ => None,
    }
}

fn indent_level(style: &BlockStyle) -> Option<u32> {
    let level = (style.indent_start_pt / INDENT_PT_PER_LEVEL).round() as u32;
    (level > 0).then_some(level)
}

/// Scalar count of non-sentinel characters before `byte_offset`.
fn prefix_scalar_len(text: &str, byte_offset: usize) -> usize {
    text[..byte_offset.min(text.len())]
        .chars()
        .filter(|ch| *ch != OBJECT_SENTINEL)
        .count()
}

/// Link target attached to the inline object at `byte_offset`, if any.
fn object_link(content: &gpui_rich::model::inline::InlineContent, byte_offset: usize) -> String {
    content
        .spans
        .iter()
        .find(|span| span.range.start <= byte_offset && byte_offset < span.range.end)
        .and_then(|span| span.style.link.as_ref())
        .map(|link| link.href.clone())
        .unwrap_or_default()
}

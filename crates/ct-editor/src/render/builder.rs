//! Convert the pure render model into a gpui-rich [`Document`].
//!
//! This is the second pipeline stage (spec §1.1): core → render model →
//! gpui-rich document. The document built here is an immutable snapshot; no
//! editing transaction or input rule is registered.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use ct_core::{AnchorExpandedState, Document as CoreDocument, NodeId};
use gpui_rich::model::block::{
    BlockKind, BlockNode, ColumnSpec, Document as RichDocument, ListId, ListKind, NumberStyle,
    TableBlock, TableBorderStyle, TableCell, TableRow,
};
use gpui_rich::model::inline::{ChipKind, ImageAssetId, InlineContent, InlineObject, InlineVAlign};
use gpui_rich::model::style::{BlockStyle, FontWeight, InlineStyle, RgbaColor};

use super::model::RenderObject;
use super::model::build_render_node;
use super::style_map::{
    base_from_base, block_style, map_span, monospace_inline, object_link_style,
    table_header_background,
};
use super::table_grid::{Grid, parse_table};
use crate::bridge::align_of;
use crate::list_edit::{ListType, leading_chars_num, parse_list_info};

/// Truncation length for placeholder labels (spec §8.3).
const LABEL_LIMIT: usize = 200;

/// Shared list identifier grouping the read-only snapshot's list items.
///
/// The read-only path renders one static document snapshot; numbering state is
/// owned by the editable path, so a single group id is enough.
const READONLY_LIST_ID: ListId = ListId(1);

/// Build the read-only gpui-rich document for one node.
///
/// Returns `None` when the node id does not exist in the document.
#[must_use]
pub fn build_document(doc: &CoreDocument, node_id: NodeId) -> Option<RichDocument> {
    let model = build_render_node(doc, node_id)?;
    let mut rich = RichDocument::new();
    let base = base_from_base(&model.base);

    let block_count = model.blocks.len();
    let block_lengths: Vec<usize> = model
        .blocks
        .iter()
        .map(|block| {
            block
                .spans
                .iter()
                .map(|span| span.text.chars().count())
                .sum()
        })
        .collect();
    let total: usize = block_lengths.iter().sum();

    let (inline_by_block, block_by_block, tail) =
        partition_objects(&model.objects, &block_lengths, total);

    for (index, block) in model.blocks.iter().enumerate() {
        let plain: String = block.spans.iter().map(|span| span.text.as_str()).collect();
        let info = parse_list_info(&plain);
        let prefix_len = leading_chars_num(info.r#type, info.num_seq);

        let mut content = InlineContent::empty();
        push_spans(&mut content, &base, &block.spans, prefix_len);
        for object in &inline_by_block[index] {
            push_inline_object(&mut content, object);
        }

        append_paragraph(&mut rich, block.justification, &block.spans, info, content);

        for object in &block_by_block[index] {
            append_block_object(&mut rich, &base, object);
        }
    }

    let mut tail_inline = InlineContent::empty();
    for object in &tail {
        if object.is_inline() {
            push_inline_object(&mut tail_inline, object);
        } else {
            append_block_object(&mut rich, &base, object);
        }
    }
    if !tail_inline.is_empty() {
        rich.add_paragraph(tail_inline, BlockStyle::default());
    }

    if block_count == 0 && rich.blocks().is_empty() {
        rich.add_paragraph(InlineContent::empty(), BlockStyle::default());
    }

    Some(rich)
}

/// Split objects into inline objects attached to a paragraph, block objects
/// attached after a paragraph, and objects past the last block (tail).
fn partition_objects(
    objects: &[RenderObject],
    lengths: &[usize],
    total: usize,
) -> (
    Vec<Vec<RenderObject>>,
    Vec<Vec<RenderObject>>,
    Vec<RenderObject>,
) {
    let n = lengths.len();
    let mut inline: Vec<Vec<RenderObject>> = vec![Vec::new(); n];
    let mut block: Vec<Vec<RenderObject>> = vec![Vec::new(); n];
    let mut tail: Vec<RenderObject> = Vec::new();

    let mut starts = Vec::with_capacity(n);
    let mut cursor = 0usize;
    for len in lengths {
        starts.push(cursor);
        cursor += len;
    }

    for object in objects {
        if n == 0 {
            tail.push(object.clone());
            continue;
        }
        let offset = object.char_offset();
        let target = if offset >= total {
            n - 1
        } else {
            starts
                .iter()
                .position(|&start| start > offset)
                .map(|pos| pos - 1)
                .unwrap_or(n - 1)
        };
        if object.is_inline() {
            inline[target].push(object.clone());
        } else {
            block[target].push(object.clone());
        }
    }

    (inline, block, tail)
}

/// Project one paragraph onto a plain paragraph or a list-item block.
///
/// Upstream persists list kind/level/number in the line-head text prefix; the
/// read-only render maps a recognized prefix onto the gpui-rich list block so
/// the bullet, number or checkbox glyph is drawn by the widget. The prefix
/// characters themselves are stripped from the inline content to avoid a
/// duplicated marker.
fn append_paragraph(
    rich: &mut RichDocument,
    justification: Option<ct_core::Justification>,
    spans: &[ct_core::TextSpan],
    info: crate::list_edit::ListInfo,
    content: InlineContent,
) {
    let align = align_of(justification.unwrap_or_default());
    match info.r#type {
        ListType::None => {
            rich.add_paragraph(content, block_style(justification, spans));
        }
        ListType::Bullet => {
            let id = rich.add_list_item(
                READONLY_LIST_ID,
                ListKind::Bullet,
                info.level as u8,
                None,
                content,
            );
            if let Some(node) = rich.find_block_mut(id) {
                node.style_mut().align = align;
            }
        }
        ListType::Todo => {
            // ☐ is unchecked; ☑ and ☒ count as checked (crossed-out done state).
            let checked = info.aux != 0;
            let id = rich.add_list_item(
                READONLY_LIST_ID,
                ListKind::Checklist,
                info.level as u8,
                Some(checked),
                content,
            );
            if let Some(node) = rich.find_block_mut(id) {
                node.style_mut().align = align;
            }
        }
        ListType::Number => {
            let id = rich.add_list_item(
                READONLY_LIST_ID,
                ListKind::Ordered(NumberStyle::Decimal),
                info.level as u8,
                None,
                content,
            );
            if let Some(node) = rich.find_block_mut(id) {
                node.style_mut().align = align;
            }
        }
    }
}

/// Push styled spans, skipping the leading `skip_prefix` scalar characters.
///
/// The prefix holds the persisted list marker (bullet glyph, checkbox or
/// number separator); it is consumed by the list block widget instead of being
/// rendered as plain text.
fn push_spans(
    content: &mut InlineContent,
    base: &InlineStyle,
    spans: &[ct_core::TextSpan],
    skip_prefix: usize,
) {
    let mut remaining = skip_prefix;
    for span in spans {
        let style = map_span(base, &span.style);
        if remaining == 0 {
            content.push_text(&span.text, style);
            continue;
        }
        let chars: Vec<char> = span.text.chars().collect();
        if chars.len() <= remaining {
            remaining -= chars.len();
            continue;
        }
        let rest: String = chars[remaining..].iter().collect();
        remaining = 0;
        content.push_text(&rest, style);
    }
}

fn push_inline_object(content: &mut InlineContent, object: &RenderObject) {
    match object {
        RenderObject::ImagePng { png, link, .. } => match png_asset(png) {
            Some((asset_id, width, height)) => {
                content.push_object(
                    InlineObject::Image {
                        asset_id,
                        alt: "embedded image".to_string(),
                        width_pt: width,
                        height_pt: height,
                        valign: InlineVAlign::Middle,
                    },
                    object_link_style(link),
                );
            }
            None => {
                // Decoding failed: a visible broken-image placeholder that still
                // carries the image's optional link so the target stays reachable.
                content.push_object(
                    InlineObject::SmartChip {
                        kind: ChipKind::Tag,
                        label: "[broken image]".to_string(),
                        accent: None,
                    },
                    object_link_style(link),
                );
            }
        },
        RenderObject::ImageAnchor {
            state, anchor_name, ..
        } => {
            content.push_object(
                InlineObject::SmartChip {
                    kind: ChipKind::Tag,
                    label: anchor_label(*state, anchor_name),
                    accent: None,
                },
                InlineStyle::default(),
            );
        }
        _ => {
            // Block objects never reach the inline channel.
            tracing::debug!("unexpected inline object in inline channel: {object:?}");
        }
    }
}

fn append_block_object(rich: &mut RichDocument, base: &InlineStyle, object: &RenderObject) {
    match object {
        RenderObject::CodeBox {
            text,
            syntax,
            justification,
            ..
        } => {
            let language = match syntax.as_str() {
                "" | "plain-text" | "custom-colors" => None,
                other => Some(other.to_owned()),
            };
            let mut content = InlineContent::empty();
            content.push_text(text, monospace_inline());
            let id = rich.add_code_block(language, content);
            if let Some(node) = rich.find_block_mut(id) {
                node.style_mut().align = align_of(*justification);
            }
        }
        RenderObject::Table {
            text,
            light,
            col_min,
            col_max,
            ..
        } => {
            let grid = parse_table(text, *col_min, *col_max);
            let table = build_table(rich, &grid, *light, base);
            let id = rich.alloc_block_id();
            rich.push_block(BlockNode::new(
                id,
                BlockKind::table(table),
                BlockStyle::default(),
            ));
        }
        RenderObject::ImageLatex {
            latex,
            justification,
            ..
        } => {
            // Degraded visible placeholder: the source is shown in monospace,
            // not compiled (B6 stays blocked; spec §11.1).
            let mut content = InlineContent::empty();
            content.push_text("[LaTeX] ", InlineStyle::default());
            content.push_text(&truncate(latex), monospace_inline());
            let mut style = BlockStyle::default();
            style.align = align_of(*justification);
            rich.add_paragraph(content, style);
        }
        RenderObject::EmbeddedFile {
            file_name,
            justification,
            ..
        } => {
            // Visible file chip carrying the name; the blob is never decoded in
            // the render layer (opening/save-as deferred to the action layer).
            let mut content = InlineContent::empty();
            content.push_object(
                InlineObject::SmartChip {
                    kind: ChipKind::Document,
                    label: format!("[file] {}", truncate(file_name)),
                    accent: None,
                },
                InlineStyle::default(),
            );
            let mut style = BlockStyle::default();
            style.align = align_of(*justification);
            rich.add_paragraph(content, style);
        }
        RenderObject::ImagePng { .. } | RenderObject::ImageAnchor { .. } => {
            // Inline objects are appended through the inline channel.
        }
    }
}

fn build_table(
    rich: &mut RichDocument,
    grid: &Grid,
    light: bool,
    base: &InlineStyle,
) -> TableBlock {
    let column_count = grid.rows.iter().map(|row| row.len()).max().unwrap_or(0);
    let columns = (0..column_count)
        .map(
            |index| match grid.col_widths.get(index).copied().flatten() {
                Some(width) => ColumnSpec::FixedPt(width.max(1.0)),
                None => ColumnSpec::Auto,
            },
        )
        .collect();

    let rows = grid
        .rows
        .iter()
        .enumerate()
        .map(|(row_index, cells)| {
            let is_header = !light && row_index == 0;
            let table_cells = cells
                .iter()
                .map(|text| {
                    let id = rich.alloc_block_id();
                    let mut content = InlineContent::empty();
                    let mut cell_style = base.clone();
                    if is_header {
                        cell_style.weight = Some(FontWeight::BOLD);
                    }
                    content.push_text(text, cell_style);
                    let block =
                        BlockNode::new(id, BlockKind::paragraph(content), BlockStyle::default());
                    let mut cell = TableCell::simple(id, vec![block]);
                    if is_header {
                        cell.background = Some(table_header_background());
                    }
                    cell
                })
                .collect();
            TableRow {
                is_header,
                cells: table_cells,
            }
        })
        .collect();

    let border_style = if light {
        TableBorderStyle {
            width_pt: 0.5,
            color: RgbaColor::rgb(0xd0, 0xd7, 0xde),
        }
    } else {
        TableBorderStyle::default()
    };

    TableBlock {
        columns,
        column_kinds: Default::default(),
        rows,
        border_style,
    }
}

fn png_asset(bytes: &[u8]) -> Option<(ImageAssetId, f32, f32)> {
    use png::Decoder;
    use std::io::Cursor;

    let mut decoder = Decoder::new(Cursor::new(bytes));
    let info = decoder.read_header_info().ok()?;
    let width = info.width as f32;
    let height = info.height as f32;
    if width == 0.0 || height == 0.0 {
        return None;
    }
    let data_uri = format!("data:image/png;base64,{}", BASE64.encode(bytes));
    let asset_id = ImageAssetId::new(&data_uri).ok()?;
    Some((asset_id, width, height))
}

/// Anchor chip label: state glyph plus the anchor name when present.
fn anchor_label(state: AnchorExpandedState, name: &str) -> String {
    let glyph = match state {
        AnchorExpandedState::None => "⚣",
        AnchorExpandedState::Expanded => "▼",
        AnchorExpandedState::Collapsed => "▶",
    };
    let trimmed = name.trim();
    if trimmed.is_empty() {
        glyph.to_string()
    } else {
        format!("{glyph} {}", truncate(trimmed))
    }
}

fn truncate(input: &str) -> String {
    let mut chars = input.chars();
    let mut out = String::new();
    let mut bytes = 0usize;
    for ch in &mut chars {
        bytes += ch.len_utf8();
        if bytes > LABEL_LIMIT {
            break;
        }
        out.push(ch);
    }
    if chars.next().is_some() {
        format!("{out}…")
    } else {
        out
    }
}

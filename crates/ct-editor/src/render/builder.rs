//! Convert the pure render model into a gpui-rich [`Document`].
//!
//! This is the second pipeline stage (spec §1.1): core → render model →
//! gpui-rich document. The document built here is an immutable snapshot; no
//! editing transaction or input rule is registered.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use ct_core::{AnchorExpandedState, Document as CoreDocument, NodeId};
use gpui_rich::model::block::{
    BlockKind, BlockNode, ColumnSpec, Document as RichDocument, TableBlock, TableBorderStyle,
    TableCell, TableRow,
};
use gpui_rich::model::inline::{ChipKind, ImageAssetId, InlineContent, InlineObject, InlineVAlign};
use gpui_rich::model::style::{BlockStyle, InlineStyle, RgbaColor};

use super::model::RenderObject;
use super::model::build_render_node;
use super::style_map::{base_from_base, block_style, map_span, object_link_style};
use super::table_grid::{Grid, parse_table};

/// Truncation length for placeholder labels (spec §8.3).
const LABEL_LIMIT: usize = 200;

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
        let mut content = InlineContent::empty();
        for span in &block.spans {
            let style = map_span(&base, &span.style);
            content.push_text(&span.text, style);
        }
        for object in &inline_by_block[index] {
            push_inline_object(&mut content, object);
        }
        rich.add_paragraph(content, block_style(block.justification, &block.spans));

        for object in &block_by_block[index] {
            append_block_object(&mut rich, object);
        }
    }

    for object in &tail {
        append_block_object(&mut rich, object);
    }

    if block_count == 0 {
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
                content.push_object(
                    InlineObject::SmartChip {
                        kind: ChipKind::Tag,
                        label: "[image]".to_string(),
                        accent: None,
                    },
                    InlineStyle::default(),
                );
            }
        },
        RenderObject::ImageAnchor { state, .. } => {
            content.push_object(
                InlineObject::SmartChip {
                    kind: ChipKind::Tag,
                    label: anchor_label(*state).to_string(),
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

fn append_block_object(rich: &mut RichDocument, object: &RenderObject) {
    match object {
        RenderObject::CodeBox { text, syntax, .. } => {
            let language = match syntax.as_str() {
                "" | "plain-text" | "custom-colors" => None,
                other => Some(other.to_string()),
            };
            rich.add_code_block(language, InlineContent::plain(text.as_str()));
        }
        RenderObject::Table {
            text,
            light,
            col_min,
            col_max,
            ..
        } => {
            let grid = parse_table(text, *col_min, *col_max);
            let table = build_table(rich, &grid, *light);
            let id = rich.alloc_block_id();
            rich.push_block(BlockNode::new(
                id,
                BlockKind::table(table),
                BlockStyle::default(),
            ));
        }
        RenderObject::ImageLatex { latex, .. } => {
            let label = format!("[LaTeX] {}", truncate(latex));
            rich.add_paragraph(InlineContent::plain(label), BlockStyle::default());
        }
        RenderObject::EmbeddedFile { file_name, .. } => {
            let label = format!("[file] {}", truncate(file_name));
            rich.add_paragraph(InlineContent::plain(label), BlockStyle::default());
        }
        RenderObject::ImagePng { .. } | RenderObject::ImageAnchor { .. } => {
            // Inline objects are appended through the inline channel.
        }
    }
}

fn build_table(rich: &mut RichDocument, grid: &Grid, light: bool) -> TableBlock {
    let column_count = grid.rows.iter().map(|row| row.len()).max().unwrap_or(0);
    let columns = (0..column_count)
        .map(
            |index| match grid.col_widths.get(index).copied().flatten() {
                Some(width) => ColumnSpec::FixedPt(width),
                None => ColumnSpec::Auto,
            },
        )
        .collect();

    let rows = grid
        .rows
        .iter()
        .enumerate()
        .map(|(row_index, cells)| {
            let table_cells = cells
                .iter()
                .map(|text| {
                    let id = rich.alloc_block_id();
                    let content = InlineContent::plain(text.as_str());
                    let block =
                        BlockNode::new(id, BlockKind::paragraph(content), BlockStyle::default());
                    TableCell::simple(id, vec![block])
                })
                .collect();
            TableRow {
                is_header: !light && row_index == 0,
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

fn anchor_label(state: AnchorExpandedState) -> &'static str {
    match state {
        AnchorExpandedState::None => "anchor",
        AnchorExpandedState::Expanded => "▼",
        AnchorExpandedState::Collapsed => "▶",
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

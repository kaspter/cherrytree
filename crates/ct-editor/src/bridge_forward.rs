//! Forward mapping: core [`NodeContent`] → gpui-rich [`Document`].
//!
//! Spec: `docs/rust/spec/editor-bridge.md` §2. Reuses the T4.3 render layer's
//! pure parsers; unlike the read-only pipeline this path keeps full reversible
//! data (no 200-char truncation, no placeholder chips).

use std::sync::Arc;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use ct_core::{AnchoredObject, NodeContent};
use gpui_rich::model::block::{
    BlockKind, BlockNode, ColumnSpec, Document as RichDocument, TableBlock, TableBorderStyle,
    TableCell, TableRow,
};
use gpui_rich::model::inline::{ChipKind, ImageAssetId, InlineContent, InlineObject, InlineVAlign};
use gpui_rich::model::payload::CustomPayload;
use gpui_rich::model::style::{BlockStyle, InlineStyle, RgbaColor};

use super::{KIND_EMB_FILE, KIND_LATEX, align_of, encode_anchor_label, encode_emb_file};
use crate::render::style_map::{block_style, map_span, object_link_style};
use crate::render::table_grid::{Grid, parse_table};

/// Build the gpui-rich snapshot for one node's content.
#[must_use]
pub fn core_to_rich(content: &NodeContent) -> RichDocument {
    let mut rich = RichDocument::new();

    let block_lengths: Vec<usize> = content.blocks.iter().map(block_char_len).collect();
    let total: usize = block_lengths.iter().sum();
    let (inline_by_block, block_by_block, tail) =
        partition(&content.anchors, &block_lengths, total);

    for (index, block) in content.blocks.iter().enumerate() {
        let mut inline = InlineContent::empty();
        for span in &block.spans {
            let style = map_span(&InlineStyle::default(), &span.style);
            inline.push_text(&span.text, style);
        }
        for object in &inline_by_block[index] {
            push_inline_object(&mut inline, object);
        }
        rich.add_paragraph(inline, block_style(block.justification, &block.spans));

        for object in &block_by_block[index] {
            append_block_object(&mut rich, object);
        }
    }

    for object in &tail {
        append_block_object(&mut rich, object);
    }

    if content.blocks.is_empty() {
        rich.add_paragraph(InlineContent::empty(), BlockStyle::default());
    }

    rich
}

/// Unicode scalar length of a block's concatenated span text.
fn block_char_len(block: &ct_core::Block) -> usize {
    block
        .spans
        .iter()
        .map(|span| span.text.chars().count())
        .sum()
}

/// Split anchors into inline objects attached to a paragraph, block objects
/// attached after a paragraph, and objects past the last block (spec §2.4).
fn partition(
    objects: &[AnchoredObject],
    lengths: &[usize],
    total: usize,
) -> (
    Vec<Vec<AnchoredObject>>,
    Vec<Vec<AnchoredObject>>,
    Vec<AnchoredObject>,
) {
    let n = lengths.len();
    let mut inline: Vec<Vec<AnchoredObject>> = vec![Vec::new(); n];
    let mut block: Vec<Vec<AnchoredObject>> = vec![Vec::new(); n];
    let mut tail: Vec<AnchoredObject> = Vec::new();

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
        if is_inline(object) {
            inline[target].push(object.clone());
        } else {
            block[target].push(object.clone());
        }
    }

    (inline, block, tail)
}

/// PNG and header anchors are inline atomic objects; everything else is block-level.
fn is_inline(object: &AnchoredObject) -> bool {
    matches!(
        object,
        AnchoredObject::ImagePng { .. } | AnchoredObject::ImageAnchor { .. }
    )
}

fn push_inline_object(content: &mut InlineContent, object: &AnchoredObject) {
    match object {
        AnchoredObject::ImagePng(inner) => {
            if inner.png.is_empty() {
                return;
            }
            let data_uri = format!("data:image/png;base64,{}", BASE64.encode(&inner.png));
            let asset = match ImageAssetId::new(&data_uri) {
                Ok(asset) => asset,
                Err(error) => {
                    tracing::debug!("bridge: image asset id unavailable: {error}");
                    return;
                }
            };
            content.push_object(
                InlineObject::Image {
                    asset_id: asset,
                    alt: String::new(),
                    width_pt: 0.0,
                    height_pt: 0.0,
                    valign: InlineVAlign::Middle,
                },
                object_link_style(&inner.link),
            );
        }
        AnchoredObject::ImageAnchor(inner) => {
            let label = encode_anchor_label(inner.state, &inner.anchor_name);
            content.push_object(
                InlineObject::SmartChip {
                    kind: ChipKind::Tag,
                    label,
                    accent: None,
                },
                InlineStyle::default(),
            );
        }
        other => {
            tracing::debug!(
                "bridge: non-inline object in inline channel: {:?}",
                other.kind()
            );
        }
    }
}

fn append_block_object(rich: &mut RichDocument, object: &AnchoredObject) {
    match object {
        AnchoredObject::CodeBox(inner) => {
            let language = match inner.syntax.as_str() {
                "" | "plain-text" | "custom-colors" => None,
                other => Some(other.to_owned()),
            };
            let mut style = BlockStyle::default();
            style.align = align_of(inner.justification);
            let id = rich.alloc_block_id();
            rich.push_block(BlockNode::new(
                id,
                BlockKind::code_block(language, InlineContent::plain(inner.text.as_str())),
                style,
            ));
        }
        AnchoredObject::TableHeavy(table) | AnchoredObject::TableLight(table) => {
            let light = matches!(object, AnchoredObject::TableLight(_));
            let grid = parse_table(&table.text, table.col_min, table.col_max);
            let table_block = build_table(rich, &grid, light);
            let id = rich.alloc_block_id();
            rich.push_block(BlockNode::new(
                id,
                BlockKind::table(table_block),
                BlockStyle::default(),
            ));
        }
        AnchoredObject::ImageLatex(inner) => {
            let mut style = BlockStyle::default();
            style.align = align_of(inner.justification);
            let id = rich.alloc_block_id();
            rich.push_block(BlockNode::new(
                id,
                BlockKind::Text {
                    kind: Arc::from(KIND_LATEX),
                    data: CustomPayload::empty(),
                    content: InlineContent::plain(inner.latex.as_str()),
                },
                style,
            ));
        }
        AnchoredObject::ImageEmbFile(inner) => {
            let encoded = encode_emb_file(inner.time, &inner.file_name, &inner.blob);
            let mut style = BlockStyle::default();
            style.align = align_of(inner.justification);
            let id = rich.alloc_block_id();
            rich.push_block(BlockNode::new(
                id,
                BlockKind::Text {
                    kind: Arc::from(KIND_EMB_FILE),
                    data: CustomPayload::empty(),
                    content: InlineContent::plain(encoded.as_str()),
                },
                style,
            ));
        }
        AnchoredObject::ImagePng(_) | AnchoredObject::ImageAnchor(_) => {
            // Inline objects are appended through the inline channel.
        }
        AnchoredObject::Link(_) => {
            // Transient view; persisted links live on the span style.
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

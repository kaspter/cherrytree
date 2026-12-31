//! Forward mapping: core [`NodeContent`] → gpui-rich [`Document`].
//!
//! Spec: `docs/rust/spec/editor-bridge.md` §2. Reuses the T4.3 render layer's
//! pure parsers; unlike the read-only pipeline this path keeps full reversible
//! data (no 200-char truncation, no placeholder chips).

use std::sync::Arc;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use ct_core::{AnchoredObject, Block, NodeContent, TextSpan};
use gpui_rich::model::block::{
    BlockKind, BlockNode, ColumnSpec, Document as RichDocument, ListId, ListKind, NumberStyle,
    TableBlock, TableBorderStyle, TableCell, TableRow,
};
use gpui_rich::model::inline::{ChipKind, ImageAssetId, InlineContent, InlineObject, InlineVAlign};
use gpui_rich::model::payload::CustomPayload;
use gpui_rich::model::style::{BlockStyle, InlineStyle, RgbaColor};

use super::{
    KIND_EMB_FILE, KIND_LATEX, align_of, encode_anchor_label, encode_emb_file,
    normalize_codebox_language,
};
use crate::list_edit::{ListType, SPACES_PER_LEVEL, leading_chars_num, parse_list_info};
use crate::render::style_map::{block_style, map_span, object_link_style};
use crate::render::table_grid::{Grid, parse_table};

/// Build the gpui-rich snapshot for one node's content.
#[must_use]
pub fn core_to_rich(content: &NodeContent) -> RichDocument {
    let mut rich = RichDocument::new();

    let block_lengths: Vec<usize> = content.blocks.iter().map(stripped_block_len).collect();
    let total: usize = block_lengths.iter().sum();
    let (inline_by_block, block_by_block, tail) =
        partition(&content.anchors, &block_lengths, total);

    let mut list_id = ListId(0);
    let mut previous_was_list = false;

    for (index, block) in content.blocks.iter().enumerate() {
        let info = parse_list_info(&block.plain_text());
        let indent = info.level.clamp(0, u8::MAX as u32) as u8;
        let list_meta: Option<(ListId, ListKind, u8, Option<bool>)> = match info.r#type {
            ListType::None => None,
            ListType::Bullet => Some((
                next_list_id(&mut list_id, previous_was_list),
                ListKind::Bullet,
                indent,
                None,
            )),
            ListType::Number => Some((
                next_list_id(&mut list_id, previous_was_list),
                ListKind::Ordered(NumberStyle::Decimal),
                indent,
                None,
            )),
            ListType::Todo => Some((
                next_list_id(&mut list_id, previous_was_list),
                ListKind::Checklist,
                indent,
                Some(info.aux != 0),
            )),
        };
        previous_was_list = list_meta.is_some();

        // The list kind / level / checked state live in the rich list-item
        // metadata; the line-head prefix must not remain in the inline text,
        // otherwise the view paints the symbol twice (own marker + glyph text).
        let body_runs: Vec<TextSpan> = match list_meta.is_some() {
            true => strip_prefix_runs(block, &info),
            false => block.spans.clone(),
        };

        let mut inline = InlineContent::empty();
        for span in &body_runs {
            let style = map_span(&InlineStyle::default(), &span.style);
            inline.push_text(&span.text, style);
        }
        for object in &inline_by_block[index] {
            push_inline_object(&mut inline, object);
        }

        match list_meta {
            Some((group, kind, level, checked)) => {
                let block_kind = BlockKind::list_item(group, kind, level, checked, inline);
                let id = rich.alloc_block_id();
                rich.push_block(BlockNode::new(
                    id,
                    block_kind,
                    block_style(block.justification, &body_runs),
                ));
            }
            None => {
                rich.add_paragraph(inline, block_style(block.justification, &block.spans));
            }
        }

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

/// Inline text length carried into the rich document: list items drop the
/// line-head prefix, so anchor offsets are partitioned against the body text.
fn stripped_block_len(block: &ct_core::Block) -> usize {
    let info = parse_list_info(&block.plain_text());
    if info.r#type == ListType::None {
        return block_char_len(block);
    }
    strip_prefix_runs(block, &info)
        .iter()
        .map(|span| span.text.chars().count())
        .sum()
}

/// Drop the persisted line-head prefix (level spaces + marker) from a list
/// item's styled runs, preserving body formatting. Mirrors
/// [`crate::list_edit::strip_body_runs`] at the bridge boundary.
fn strip_prefix_runs(block: &Block, info: &crate::list_edit::ListInfo) -> Vec<TextSpan> {
    let mut drop =
        info.level as usize * SPACES_PER_LEVEL + leading_chars_num(info.r#type, info.num_seq);
    let mut body: Vec<TextSpan> = Vec::new();
    for span in &block.spans {
        if drop == 0 {
            body.push(span.clone());
            continue;
        }
        let run_len = span.text.chars().count();
        if run_len <= drop {
            drop -= run_len;
        } else {
            let rest: String = span.text.chars().skip(drop).collect();
            body.push(TextSpan::new(rest, span.style.clone()));
            drop = 0;
        }
    }
    body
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

/// Advance the list group id: a fresh contiguous list run opens a new id; a
/// continuing item keeps the previous group id (gpui-rich numbering groups).
fn next_list_id(id: &mut ListId, previous_was_list: bool) -> ListId {
    if !previous_was_list {
        id.0 += 1;
    }
    *id
}

fn append_block_object(rich: &mut RichDocument, object: &AnchoredObject) {
    match object {
        AnchoredObject::CodeBox(inner) => {
            let language = normalize_codebox_language(&inner.syntax);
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

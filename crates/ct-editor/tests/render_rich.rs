//! Read-only rich-content render snapshots (T10.4).
//!
//! Drives the core → render model → gpui-rich pipeline with synthesized
//! [`NodeContent`] and asserts the real block/object/style mapping: tables,
//! code blocks, lists/todos, inline images, anchors, LaTeX/embedded-file
//! placeholders, links and boundary inputs. No GPUI window is required.

#![forbid(unsafe_code)]

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use ct_core::{
    AnchorExpandedState, AnchoredObject, Block, CodeBox, Document, EmbeddedFile, ImageAnchor,
    ImageLatex, ImagePng, Justification, NodeContent, NodeData, NodeId, SpanStyle, StorageKind,
    Table, TextSpan, Weight,
};
use ct_editor::render::builder::build_document;
use gpui_rich::model::block::{
    BlockNode, Document as RichDocument, ListKind, NumberStyle, TableCell,
};
use gpui_rich::model::inline::{ChipKind, InlineObject, InlineVAlign};
use gpui_rich::model::style::{FontWeight, RgbaColor, StyleId};

/// One-pixel PNG used to exercise the valid-image path.
const ONE_PIXEL_PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGP4z8DwHwAFAAH/iZk9HQAAAABJRU5ErkJggg==";

fn plain(text: &str) -> TextSpan {
    TextSpan::plain(text)
}

fn styled(text: &str, style: SpanStyle) -> TextSpan {
    TextSpan::new(text, style)
}

fn one_block(spans: Vec<TextSpan>) -> NodeContent {
    NodeContent::from_parts(vec![Block::new(None, spans)], Vec::new())
}

fn make_doc(content: NodeContent) -> (Document, NodeId) {
    let mut doc = Document::with_storage_kind(StorageKind::Ctb);
    let mut data = NodeData::new("rich node");
    data.syntax = ct_core::RICH_TEXT_SYNTAX.to_owned();
    let id = doc.create_node(NodeId::ROOT, data, content).unwrap();
    (doc, id)
}

fn snapshot(content: NodeContent) -> RichDocument {
    let (doc, id) = make_doc(content);
    build_document(&doc, id).expect("read-only snapshot builds")
}

fn first_block(doc: &RichDocument) -> &BlockNode {
    doc.blocks().first().expect("at least one block")
}

fn cell_text(cell: &TableCell) -> String {
    cell.blocks
        .iter()
        .filter_map(|block| block.kind().inline_content())
        .map(|content| content.text.as_str())
        .collect()
}

// ---------------------------------------------------------------------------
// Paragraph / character / link styles
// ---------------------------------------------------------------------------

#[test]
fn plain_paragraph_renders_text_block() {
    let doc = snapshot(one_block(vec![plain("hello world")]));
    assert_eq!(doc.blocks().len(), 1);
    let content = first_block(&doc)
        .kind()
        .inline_content()
        .expect("paragraph content");
    assert_eq!(content.text, "hello world");
}

#[test]
fn bold_span_maps_to_weight() {
    let mut style = SpanStyle::plain();
    style.weight = Some(Weight::Heavy);
    let doc = snapshot(one_block(vec![styled("bold", style)]));
    let content = first_block(&doc)
        .kind()
        .inline_content()
        .expect("paragraph content");
    let span = content.spans.first().expect("one style span");
    assert_eq!(span.style.weight, Some(FontWeight::BOLD));
}

#[test]
fn heading_scale_maps_to_named_heading_block() {
    let mut style = SpanStyle::plain();
    style.scale = Some(ct_core::TextScale::H1);
    let doc = snapshot(one_block(vec![styled("Title", style)]));
    let style = first_block(&doc).style();
    assert_eq!(style.named_style, Some(StyleId::heading(1)));
}

#[test]
fn webs_link_span_keeps_href_and_web_color() {
    let mut style = SpanStyle::plain();
    style.link = Some("webs https://example.com".to_owned());
    let doc = snapshot(one_block(vec![styled("site", style)]));
    let content = first_block(&doc)
        .kind()
        .inline_content()
        .expect("paragraph content");
    let span = content.spans.first().expect("one style span");
    let link = span.style.link.as_ref().expect("link target");
    assert_eq!(link.href, "webs https://example.com");
    assert_eq!(span.style.color, Some(RgbaColor::rgb(0x00, 0x89, 0xff)));
}

#[test]
fn node_file_fold_links_use_respective_colors() {
    let cases = [
        ("node 4", Some(RgbaColor::rgb(0x07, 0x83, 0x1c))),
        ("file ZW1wbGU=", Some(RgbaColor::rgb(0x8b, 0x69, 0x14))),
        ("fold ZW1wbGU=", Some(RgbaColor::rgb(0x7f, 0x7f, 0x7f))),
    ];
    for (target, expected) in cases {
        let mut style = SpanStyle::plain();
        style.link = Some(target.to_owned());
        let doc = snapshot(one_block(vec![styled("x", style)]));
        let content = first_block(&doc)
            .kind()
            .inline_content()
            .expect("paragraph content");
        let span = content.spans.first().expect("one style span");
        assert_eq!(span.style.color, expected, "target {target}");
    }
}

// ---------------------------------------------------------------------------
// Lists and todos
// ---------------------------------------------------------------------------

#[test]
fn bullet_item_mapped_to_bullet_list() {
    let doc = snapshot(one_block(vec![plain("• item one")]));
    let item = first_block(&doc)
        .kind()
        .list_item_data()
        .expect("list item");
    assert_eq!(item.kind, ListKind::Bullet);
    assert!(item.checked.is_none());
    let content = first_block(&doc)
        .kind()
        .inline_content()
        .expect("item content");
    assert_eq!(content.text, "item one");
}

#[test]
fn numbered_item_mapped_to_ordered_list() {
    let doc = snapshot(one_block(vec![plain("2. second")]));
    let item = first_block(&doc)
        .kind()
        .list_item_data()
        .expect("list item");
    assert_eq!(item.kind, ListKind::Ordered(NumberStyle::Decimal));
    let content = first_block(&doc)
        .kind()
        .inline_content()
        .expect("item content");
    assert_eq!(content.text, "second");
}

#[test]
fn unchecked_todo_maps_to_checklist_false() {
    let doc = snapshot(one_block(vec![plain("☐ todo")]));
    let item = first_block(&doc)
        .kind()
        .list_item_data()
        .expect("list item");
    assert_eq!(item.kind, ListKind::Checklist);
    assert_eq!(item.checked, Some(false));
}

#[test]
fn checked_todo_maps_to_checklist_true() {
    for marker in ["☑", "☒"] {
        let doc = snapshot(one_block(vec![plain(&format!("{marker} done"))]));
        let item = first_block(&doc)
            .kind()
            .list_item_data()
            .expect("list item");
        assert_eq!(item.kind, ListKind::Checklist);
        assert_eq!(item.checked, Some(true), "marker {marker}");
    }
}

#[test]
fn nested_indent_level_propagates_to_list_item() {
    let doc = snapshot(one_block(vec![plain("   • nested")]));
    let item = first_block(&doc)
        .kind()
        .list_item_data()
        .expect("list item");
    assert_eq!(item.indent_level, 1);
}

// ---------------------------------------------------------------------------
// Code boxes
// ---------------------------------------------------------------------------

#[test]
fn code_block_carries_language_and_monospace_body() {
    let content = NodeContent::from_parts(
        Vec::new(),
        vec![AnchoredObject::CodeBox(CodeBox {
            char_offset: 0,
            justification: Justification::Left,
            text: "println!(\"x\");".to_owned(),
            syntax: "rust".to_owned(),
            width: 300,
            height: 120,
            width_in_pixels: true,
            highlight_brackets: false,
            show_line_numbers: false,
        })],
    );
    let doc = snapshot(content);
    let block = first_block(&doc);
    let code = block.kind().code_block_data().expect("code block");
    assert_eq!(code.language, Some("rust".to_owned()));
    let inline = block.kind().inline_content().expect("code body content");
    let span = inline.spans.first().expect("code span");
    assert_eq!(span.style.inline_code, Some(true));
    assert!(span.style.font_family.is_some());
}

#[test]
fn plain_text_codebox_has_no_language_label() {
    for syntax in ["", "plain-text", "custom-colors"] {
        let content = NodeContent::from_parts(
            Vec::new(),
            vec![AnchoredObject::CodeBox(CodeBox {
                char_offset: 0,
                justification: Justification::Left,
                text: "body".to_owned(),
                syntax: syntax.to_owned(),
                width: 100,
                height: 50,
                width_in_pixels: false,
                highlight_brackets: false,
                show_line_numbers: false,
            })],
        );
        let doc = snapshot(content);
        let code = first_block(&doc)
            .kind()
            .code_block_data()
            .expect("code block");
        assert!(code.language.is_none(), "syntax {syntax}");
    }
}

// ---------------------------------------------------------------------------
// Tables
// ---------------------------------------------------------------------------

fn table_snippet(col_widths: &str) -> String {
    format!(
        r#"<table col_min="40" col_max="105" col_widths="{col_widths}">
        <row><cell>Head A</cell><cell>Head B</cell></row>
        <row><cell>body 1</cell><cell>body 2</cell></row>
        </table>"#
    )
}

fn heavy_table(text: String) -> NodeContent {
    NodeContent::from_parts(
        Vec::new(),
        vec![AnchoredObject::TableHeavy(Table {
            char_offset: 0,
            justification: Justification::Left,
            text,
            col_min: 40,
            col_max: 105,
        })],
    )
}

fn table_block(doc: &RichDocument) -> &gpui_rich::model::block::TableBlock {
    first_block(doc)
        .kind()
        .table_block()
        .expect("builtin table block")
}

#[test]
fn heavy_table_header_row_flagged_with_background() {
    let doc = snapshot(heavy_table(table_snippet("105,75")));
    let table = table_block(&doc);
    assert_eq!(table.rows.len(), 2);
    assert!(table.rows[0].is_header);
    assert!(!table.rows[1].is_header);
    assert!(table.rows[0].cells[0].background.is_some());
    assert!(table.rows[1].cells[0].background.is_none());
}

#[test]
fn light_table_renders_without_header() {
    let content = NodeContent::from_parts(
        Vec::new(),
        vec![AnchoredObject::TableLight(Table {
            char_offset: 0,
            justification: Justification::Left,
            text: table_snippet("105,75"),
            col_min: 40,
            col_max: 105,
        })],
    );
    let doc = snapshot(content);
    let table = table_block(&doc);
    assert!(table.rows.iter().all(|row| !row.is_header));
}

#[test]
fn table_column_widths_map_to_fixed_pt() {
    let doc = snapshot(heavy_table(table_snippet("105,75")));
    let table = table_block(&doc);
    match &table.columns[0] {
        gpui_rich::model::block::ColumnSpec::FixedPt(width) => assert_eq!(*width, 105.0),
        other => panic!("expected fixed width, got {other:?}"),
    }
    match &table.columns[1] {
        gpui_rich::model::block::ColumnSpec::FixedPt(width) => assert_eq!(*width, 75.0),
        other => panic!("expected fixed width, got {other:?}"),
    }
}

#[test]
fn table_cell_text_is_preserved() {
    let doc = snapshot(heavy_table(table_snippet("105,75")));
    let table = table_block(&doc);
    assert_eq!(cell_text(&table.rows[0].cells[0]), "Head A");
    assert_eq!(cell_text(&table.rows[1].cells[1]), "body 2");
}

// ---------------------------------------------------------------------------
// Images, anchors, embedded files, LaTeX
// ---------------------------------------------------------------------------

#[test]
fn valid_png_renders_inline_image_object() {
    let png = BASE64.decode(ONE_PIXEL_PNG).expect("1x1 png decodes");
    let content = NodeContent::from_parts(
        vec![Block::new(None, vec![plain("before")])],
        vec![AnchoredObject::ImagePng(ImagePng {
            char_offset: 6,
            justification: Justification::Left,
            png,
            link: String::new(),
        })],
    );
    let doc = snapshot(content);
    let inline = first_block(&doc)
        .kind()
        .inline_content()
        .expect("paragraph content");
    let object = inline.objects.first().expect("inline image object");
    match &object.object {
        InlineObject::Image {
            width_pt,
            height_pt,
            valign,
            ..
        } => {
            assert_eq!(*width_pt, 1.0);
            assert_eq!(*height_pt, 1.0);
            assert_eq!(*valign, InlineVAlign::Middle);
        }
        other => panic!("expected image object, got {other:?}"),
    }
}

#[test]
fn invalid_png_falls_back_to_broken_image_chip_with_link() {
    let content = NodeContent::from_parts(
        vec![Block::new(None, vec![plain("before")])],
        vec![AnchoredObject::ImagePng(ImagePng {
            char_offset: 6,
            justification: Justification::Left,
            png: vec![1, 2, 3, 4],
            link: "webs https://broken.example".to_owned(),
        })],
    );
    let doc = snapshot(content);
    let inline = first_block(&doc)
        .kind()
        .inline_content()
        .expect("paragraph content");
    let object = inline.objects.first().expect("placeholder object");
    match &object.object {
        InlineObject::SmartChip { kind, label, .. } => {
            assert_eq!(*kind, ChipKind::Tag);
            assert_eq!(label, "[broken image]");
        }
        other => panic!("expected placeholder chip, got {other:?}"),
    }
    let style = inline
        .spans
        .iter()
        .find(|span| span.style.link.is_some())
        .expect("placeholder keeps link style");
    assert_eq!(
        style.style.link.as_ref().expect("link").href,
        "webs https://broken.example"
    );
}

#[test]
fn anchor_three_states_render_state_glyph_and_name() {
    let cases = [
        (AnchorExpandedState::Collapsed, "▶ hdr"),
        (AnchorExpandedState::Expanded, "▼ hdr"),
        (AnchorExpandedState::None, "⚣ hdr"),
    ];
    for (state, expected) in cases {
        let content = NodeContent::from_parts(
            Vec::new(),
            vec![AnchoredObject::ImageAnchor(ImageAnchor {
                char_offset: 0,
                justification: Justification::Left,
                anchor_name: "hdr".to_owned(),
                state,
            })],
        );
        let doc = snapshot(content);
        let inline = first_block(&doc)
            .kind()
            .inline_content()
            .expect("anchor content");
        let object = inline.objects.first().expect("anchor chip");
        match &object.object {
            InlineObject::SmartChip { label, .. } => assert_eq!(label, expected),
            other => panic!("expected anchor chip, got {other:?}"),
        }
    }
}

#[test]
fn latex_degraded_placeholder_shows_source_in_monospace() {
    let content = NodeContent::from_parts(
        Vec::new(),
        vec![AnchoredObject::ImageLatex(ImageLatex {
            char_offset: 0,
            justification: Justification::Left,
            latex: r"\frac{a}{b}".to_owned(),
        })],
    );
    let doc = snapshot(content);
    let inline = first_block(&doc)
        .kind()
        .inline_content()
        .expect("latex placeholder content");
    assert!(inline.text.contains("[LaTeX]"));
    assert!(inline.text.contains(r"\frac{a}{b}"));
    let source_span = inline
        .spans
        .iter()
        .find(|span| span.style.inline_code == Some(true))
        .expect("source shown in monospace");
    assert!(source_span.style.font_family.is_some());
}

#[test]
fn embedded_file_shows_name_chip_without_decoding_blob() {
    let content = NodeContent::from_parts(
        Vec::new(),
        vec![AnchoredObject::ImageEmbFile(EmbeddedFile {
            char_offset: 0,
            justification: Justification::Left,
            file_name: "report.txt".to_owned(),
            blob: b"binary \x00\x01".to_vec(),
            time: 1_700_000_000,
        })],
    );
    let doc = snapshot(content);
    let inline = first_block(&doc)
        .kind()
        .inline_content()
        .expect("file placeholder content");
    let object = inline.objects.first().expect("file chip");
    match &object.object {
        InlineObject::SmartChip { kind, label, .. } => {
            assert_eq!(*kind, ChipKind::Document);
            assert_eq!(label, "[file] report.txt");
        }
        other => panic!("expected file chip, got {other:?}"),
    }
}

// ---------------------------------------------------------------------------
// Boundary and malformed input
// ---------------------------------------------------------------------------

#[test]
fn empty_node_renders_single_empty_paragraph() {
    let doc = snapshot(NodeContent::default());
    assert_eq!(doc.blocks().len(), 1);
    let inline = first_block(&doc)
        .kind()
        .inline_content()
        .expect("empty paragraph");
    assert!(inline.text.is_empty());
}

#[test]
fn malformed_table_snippet_does_not_panic() {
    let content = heavy_table("not a table".to_owned());
    let doc = snapshot(content);
    let table = first_block(&doc)
        .kind()
        .table_block()
        .expect("table block still built");
    assert!(table.rows.is_empty());
}

#[test]
fn overlong_placeholder_label_is_truncated() {
    let long_name = "x".repeat(260);
    let content = NodeContent::from_parts(
        Vec::new(),
        vec![AnchoredObject::ImageEmbFile(EmbeddedFile {
            char_offset: 0,
            justification: Justification::Left,
            file_name: long_name.clone(),
            blob: Vec::new(),
            time: 0,
        })],
    );
    let doc = snapshot(content);
    let inline = first_block(&doc)
        .kind()
        .inline_content()
        .expect("file placeholder content");
    let object = inline.objects.first().expect("file chip");
    match &object.object {
        InlineObject::SmartChip { label, .. } => {
            assert!(label.ends_with("…"));
            // "[file] " prefix (7) + 200-char source + ellipsis (1).
            assert!(label.chars().count() <= 208);
        }
        other => panic!("expected file chip, got {other:?}"),
    }
}

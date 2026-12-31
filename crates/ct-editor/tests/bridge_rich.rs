//! T10.2 rich-content bridge round-trip tests.
//!
//! Exercises `core_to_rich` / `rich_to_core` on tables (heavy/light, widths,
//! escaped cells, uneven rows), code boxes, bullet/numbered/todo lists,
//! PNGs, anchors (three expansion states), embedded files, LaTeX and
//! span links. Reversible fields are asserted equal after the round-trip;
//! items listed as irreversible in `spec/editor-bridge.md` §5.2 are excluded
//! from equality assertions. Headless only: no GPUI window, no fixtures.

#![forbid(unsafe_code)]

use std::sync::Arc;

use ct_core::{
    AnchorExpandedState, AnchoredObject, Block, CodeBox, EmbeddedFile, ImageAnchor, ImageLatex,
    ImagePng, Justification, NodeContent, SpanStyle, Table, TextSpan,
};
use ct_editor::render::table_grid::parse_table;
use ct_editor::{core_to_rich, rich_to_core};
use gpui_rich::model::block::{
    BlockKind, BlockNode, ColumnSpec, Document as RichDocument, ListId, ListKind, NumberStyle,
    TableBlock, block_kinds,
};
use gpui_rich::model::edit::{GridCommand, TableTarget};
use gpui_rich::model::inline::InlineContent;
use gpui_rich::model::payload::CustomPayload;
use gpui_rich::model::selection::DocPos;
use gpui_rich::model::style::BlockStyle;

// ---------------------------------------------------------------------------
// Core builders
// ---------------------------------------------------------------------------

fn plain(text: &str) -> TextSpan {
    TextSpan::plain(text)
}

fn block(spans: Vec<TextSpan>) -> Block {
    Block::new(None, spans)
}

fn content(blocks: Vec<Block>, anchors: Vec<AnchoredObject>) -> NodeContent {
    NodeContent::from_parts(blocks, anchors)
}

fn escape_cell(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Build a persisted `<table>` snippet. `widths` is the raw `col_widths`
/// attribute string (empty when absent).
fn table_snippet(rows: &[&[&str]], widths: &str, is_light: bool) -> String {
    let mut out = String::from("<table");
    if !widths.is_empty() {
        out.push_str(&format!(" col_widths=\"{widths}\""));
    }
    if is_light {
        out.push_str(" is_light=\"1\"");
    }
    out.push('>');
    for row in rows {
        out.push_str("<row>");
        for cell in *row {
            out.push_str("<cell>");
            out.push_str(&escape_cell(cell));
            out.push_str("</cell>");
        }
        out.push_str("</row>");
    }
    out.push_str("</table>");
    out
}

fn find_table(rich: &RichDocument) -> TableBlock {
    rich.blocks()
        .iter()
        .find_map(|node| match node.kind() {
            BlockKind::Grid { table, .. } => Some(table.clone()),
            _ => None,
        })
        .expect("expected a table block")
}

// ---------------------------------------------------------------------------
// Tables
// ---------------------------------------------------------------------------

#[test]
fn heavy_table_roundtrips_header_cells_and_widths() {
    let snippet = table_snippet(
        &[&["Name", "Score"], &["Ada", "97"], &["Lin", "82"]],
        "105,75",
        false,
    );
    let src = content(
        Vec::new(),
        vec![AnchoredObject::TableHeavy(Table {
            char_offset: 0,
            justification: Justification::Left,
            text: snippet,
            col_min: 60,
            col_max: 60,
        })],
    );

    let rich = core_to_rich(&src);
    let grid = find_table(&rich);
    assert!(
        grid.rows[0].is_header,
        "heavy table first row is the header"
    );
    assert_eq!(
        grid.columns,
        vec![ColumnSpec::FixedPt(105.0), ColumnSpec::FixedPt(75.0)]
    );

    let back = rich_to_core(&rich);
    let AnchoredObject::TableHeavy(restored) = &back.anchors[0] else {
        panic!("expected heavy table anchor");
    };
    let parsed = parse_table(&restored.text, restored.col_min, restored.col_max);
    assert_eq!(
        parsed.rows,
        vec![
            vec!["Name".to_owned(), "Score".to_owned()],
            vec!["Ada".to_owned(), "97".to_owned()],
            vec!["Lin".to_owned(), "82".to_owned()],
        ]
    );
    assert_eq!(parsed.col_widths, vec![Some(105.0), Some(75.0)]);
}

#[test]
fn light_table_roundtrips_variant_without_header() {
    let snippet = table_snippet(&[&["a", "b"], &["c", "d"]], "", true);
    let src = content(
        Vec::new(),
        vec![AnchoredObject::TableLight(Table {
            char_offset: 0,
            justification: Justification::Left,
            text: snippet,
            col_min: 0,
            col_max: 0,
        })],
    );

    let rich = core_to_rich(&src);
    let grid = find_table(&rich);
    assert!(
        grid.rows.iter().all(|row| !row.is_header),
        "light table has no header row"
    );

    let back = rich_to_core(&rich);
    let AnchoredObject::TableLight(restored) = &back.anchors[0] else {
        panic!("expected light table anchor");
    };
    let parsed = parse_table(&restored.text, restored.col_min, restored.col_max);
    assert_eq!(
        parsed.rows,
        vec![
            vec!["a".to_owned(), "b".to_owned()],
            vec!["c".to_owned(), "d".to_owned()],
        ]
    );
}

#[test]
fn table_special_characters_roundtrip() {
    let cells = [
        "a & b",
        "x < y",
        "z > w",
        "quote \"q\"",
        "pipe | v",
        "ünicode ☕",
    ];
    let snippet = table_snippet(&[&cells], "", false);
    let src = content(
        Vec::new(),
        vec![AnchoredObject::TableHeavy(Table {
            char_offset: 0,
            justification: Justification::Left,
            text: snippet,
            col_min: 0,
            col_max: 0,
        })],
    );

    let back = rich_to_core(&core_to_rich(&src));
    let AnchoredObject::TableHeavy(restored) = &back.anchors[0] else {
        panic!("expected heavy table");
    };
    let parsed = parse_table(&restored.text, restored.col_min, restored.col_max);
    assert_eq!(
        parsed.rows[0],
        cells.iter().map(|c| c.to_string()).collect::<Vec<_>>()
    );
}

#[test]
fn table_single_cell_and_uneven_rows_do_not_panic() {
    let snippet = table_snippet(&[&["only"], &["one", "two", "three"]], "", false);
    let src = content(
        Vec::new(),
        vec![AnchoredObject::TableHeavy(Table {
            char_offset: 0,
            justification: Justification::Left,
            text: snippet,
            col_min: 0,
            col_max: 0,
        })],
    );

    let rich = core_to_rich(&src);
    let grid = find_table(&rich);
    assert_eq!(grid.rows.len(), 2);
    assert_eq!(grid.columns.len(), 3, "column count follows the widest row");

    let back = rich_to_core(&rich);
    assert_eq!(back.anchors.len(), 1, "uneven rows keep a single anchor");
}

#[test]
fn table_missing_widths_fall_back_to_auto() {
    let snippet = table_snippet(&[&["x", "y"]], "", true);
    let src = content(
        Vec::new(),
        vec![AnchoredObject::TableLight(Table {
            char_offset: 0,
            justification: Justification::Left,
            text: snippet,
            col_min: 0,
            col_max: 0,
        })],
    );

    let rich = core_to_rich(&src);
    let grid = find_table(&rich);
    assert!(grid.columns.iter().all(|c| matches!(c, ColumnSpec::Auto)));

    let back = rich_to_core(&rich);
    let AnchoredObject::TableLight(restored) = &back.anchors[0] else {
        panic!("expected light table");
    };
    let parsed = parse_table(&restored.text, restored.col_min, restored.col_max);
    assert_eq!(parsed.col_widths, Vec::<Option<f32>>::new());
}

// ---------------------------------------------------------------------------
// Code boxes
// ---------------------------------------------------------------------------

#[test]
fn codebox_text_syntax_justification_roundtrip() {
    let src = content(
        Vec::new(),
        vec![AnchoredObject::CodeBox(CodeBox {
            char_offset: 0,
            justification: Justification::Right,
            text: "println!(\"x\");".to_owned(),
            syntax: "rust".to_owned(),
            width: 300,
            height: 120,
            width_in_pixels: true,
            highlight_brackets: true,
            show_line_numbers: false,
        })],
    );

    let rich = core_to_rich(&src);
    let node = rich
        .blocks()
        .iter()
        .find(|node| {
            matches!(node.kind(), BlockKind::Text { kind, .. } if kind.as_ref() == block_kinds::CODE_BLOCK)
        })
        .expect("code block present");
    let data = node.kind().code_block_data().expect("code block data");
    assert_eq!(data.language, Some("rust".to_owned()));

    let back = rich_to_core(&rich);
    let AnchoredObject::CodeBox(restored) = &back.anchors[0] else {
        panic!("expected codebox");
    };
    assert_eq!(restored.text, "println!(\"x\");");
    assert_eq!(restored.syntax, "rust");
    assert_eq!(restored.justification, Justification::Right);
}

#[test]
fn codebox_language_normalization() {
    for syntax in ["", "plain-text", "custom-colors"] {
        let src = content(
            Vec::new(),
            vec![AnchoredObject::CodeBox(CodeBox {
                char_offset: 0,
                justification: Justification::Left,
                text: "code".to_owned(),
                syntax: syntax.to_owned(),
                width: 0,
                height: 0,
                width_in_pixels: false,
                highlight_brackets: false,
                show_line_numbers: false,
            })],
        );
        let rich = core_to_rich(&src);
        let node = rich
            .blocks()
            .iter()
            .find(|node| {
                matches!(node.kind(), BlockKind::Text { kind, .. } if kind.as_ref() == block_kinds::CODE_BLOCK)
            })
            .expect("code block present");
        assert!(
            node.kind()
                .code_block_data()
                .expect("data")
                .language
                .is_none(),
            "syntax {syntax:?} normalizes to None"
        );

        let back = rich_to_core(&rich);
        let AnchoredObject::CodeBox(restored) = &back.anchors[0] else {
            panic!("expected codebox");
        };
        assert_eq!(restored.syntax, "");
    }
}

#[test]
fn codebox_multiline_text_roundtrip() {
    let text = "fn main() {\n    println!(\"hi\");\n}\n";
    let src = content(
        Vec::new(),
        vec![AnchoredObject::CodeBox(CodeBox {
            char_offset: 0,
            justification: Justification::Center,
            text: text.to_owned(),
            syntax: "c".to_owned(),
            width: 0,
            height: 0,
            width_in_pixels: false,
            highlight_brackets: false,
            show_line_numbers: false,
        })],
    );

    let back = rich_to_core(&core_to_rich(&src));
    let AnchoredObject::CodeBox(restored) = &back.anchors[0] else {
        panic!("expected codebox");
    };
    assert_eq!(restored.text, text);
    assert_eq!(restored.justification, Justification::Center);
}

// ---------------------------------------------------------------------------
// Lists / todos
// ---------------------------------------------------------------------------

#[test]
fn bullet_list_maps_to_list_item() {
    let src = content(vec![block(vec![plain("• first item")])], Vec::new());

    let rich = core_to_rich(&src);
    let (node, item) = rich
        .blocks()
        .iter()
        .find_map(|node| node.kind().list_item_data().map(|data| (node, data)))
        .expect("list item present");
    assert_eq!(item.kind, ListKind::Bullet);
    assert_eq!(item.checked, None);
    // The prefix glyph stays in metadata; the inline text carries body only,
    // so the editable view never paints a second symbol.
    assert_eq!(
        node.kind().inline_content().expect("text").text,
        "first item"
    );

    let back = rich_to_core(&rich);
    assert_eq!(back.plain_text(), "• first item");
}

#[test]
fn todo_checked_states_roundtrip() {
    // ☒ (third-state) maps to checked=true like ☑; the reverse canonical
    // checklist glyph is ☑ for checked, ☐ for unchecked.
    for (glyph, checked, back_glyph) in [("☐", false, "☐"), ("☑", true, "☑"), ("☒", true, "☑")]
    {
        let src = content(
            vec![block(vec![plain(&format!("{glyph} task"))])],
            Vec::new(),
        );
        let rich = core_to_rich(&src);
        let item = rich
            .blocks()
            .iter()
            .find_map(|node| node.kind().list_item_data())
            .expect("todo item present");
        assert_eq!(item.kind, ListKind::Checklist);
        assert_eq!(
            item.checked,
            Some(checked),
            "glyph {glyph} maps to checked {checked}"
        );

        let back = rich_to_core(&rich);
        assert_eq!(back.plain_text(), format!("{back_glyph} task"));
    }
}

#[test]
fn numbered_list_maps_to_ordered_decimal() {
    let src = content(
        vec![
            block(vec![plain("1. first")]),
            block(vec![plain("2. second")]),
        ],
        Vec::new(),
    );

    let rich = core_to_rich(&src);
    let items: Vec<_> = rich
        .blocks()
        .iter()
        .filter_map(|node| node.kind().list_item_data())
        .collect();
    assert_eq!(items.len(), 2);
    assert_eq!(items[0].kind, ListKind::Ordered(NumberStyle::Decimal));
    assert_eq!(items[1].kind, ListKind::Ordered(NumberStyle::Decimal));

    let back = rich_to_core(&rich);
    assert_eq!(back.plain_text(), "1. first2. second");
}

#[test]
fn indented_list_level_carried() {
    let src = content(vec![block(vec![plain("   • nested")])], Vec::new());

    let rich = core_to_rich(&src);
    let item = rich
        .blocks()
        .iter()
        .find_map(|node| node.kind().list_item_data())
        .expect("list item present");
    assert_eq!(item.indent_level, 1);

    let back = rich_to_core(&rich);
    assert_eq!(back.plain_text(), "   • nested");
}

#[test]
fn bare_toggle_list_item_restores_prefix_on_reverse() {
    // Items created by ToggleList carry bare body text in the rich model; the
    // reverse bridge must synthesize the canonical line-head prefix from the
    // metadata, otherwise the list type is lost on save.
    let cases = [
        (ListKind::Bullet, 0u8, None, "bullet body", "• bullet body"),
        (ListKind::Checklist, 0, Some(true), "done", "☑ done"),
        (ListKind::Checklist, 0, None, "todo", "☐ todo"),
        (
            ListKind::Ordered(NumberStyle::Decimal),
            0,
            None,
            "ordered body",
            "1. ordered body",
        ),
        (ListKind::Bullet, 1, None, "nested body", "   • nested body"),
    ];
    for (kind, level, checked, text, expected) in cases {
        let mut doc = RichDocument::new();
        let id = doc.alloc_block_id();
        doc.push_block(BlockNode::new(
            id,
            BlockKind::list_item(ListId(1), kind, level, checked, InlineContent::plain(text)),
            BlockStyle::default(),
        ));
        let back = rich_to_core(&doc);
        assert_eq!(back.plain_text(), expected);
    }
}

#[test]
fn ordered_items_renumber_per_indent_level() {
    let mut doc = RichDocument::new();
    let items = [
        (ListId(1), ListKind::Ordered(NumberStyle::Decimal), 0u8, "a"),
        (ListId(1), ListKind::Ordered(NumberStyle::Decimal), 0, "b"),
        (ListId(2), ListKind::Ordered(NumberStyle::Decimal), 1, "c"),
        (ListId(2), ListKind::Ordered(NumberStyle::Decimal), 1, "d"),
        (ListId(1), ListKind::Ordered(NumberStyle::Decimal), 0, "e"),
    ];
    for (list_id, kind, level, text) in items {
        let id = doc.alloc_block_id();
        doc.push_block(BlockNode::new(
            id,
            BlockKind::list_item(list_id, kind, level, None, InlineContent::plain(text)),
            BlockStyle::default(),
        ));
    }

    let back = rich_to_core(&doc);
    assert_eq!(back.plain_text(), "1. a2. b   1. c   2. d3. e");
}

// ---------------------------------------------------------------------------
// Tables
// ---------------------------------------------------------------------------

fn first_table(back: &NodeContent) -> &Table {
    back.anchors
        .iter()
        .find_map(|object| match object {
            AnchoredObject::TableHeavy(table) | AnchoredObject::TableLight(table) => Some(table),
            _ => None,
        })
        .expect("expected a table anchor")
}

#[test]
fn inserted_table_command_transaction_roundtrips() {
    // Real gpui-rich command transaction (InsertTable) applied to a model
    // document; the reverse bridge must surface the new grid as a table anchor.
    let mut doc = core_to_rich(&NodeContent::from_plain_text("hello"));
    let block = doc.blocks()[0].id();
    let pos = DocPos::top_level(block, 5);
    let txn = doc
        .build_insert_table_transaction(&pos, 2, 2, false, None)
        .expect("insert table transaction");
    doc.apply(txn);

    let back = rich_to_core(&doc);
    let table = first_table(&back);
    let parsed = parse_table(&table.text, table.col_min, table.col_max);
    assert_eq!(parsed.rows.len(), 2, "inserted table keeps two rows");
    assert_eq!(parsed.rows[0].len(), 2, "inserted table keeps two columns");
}

#[test]
fn inserted_table_coexists_with_existing_block_anchors() {
    // Field node e already carries baseline block-level anchors (codebox,
    // tables, image); a newly inserted table must not displace or hide them.
    let src = content(
        vec![block(vec![plain("before")])],
        vec![AnchoredObject::CodeBox(CodeBox {
            char_offset: 6,
            justification: Justification::Left,
            text: "code".to_owned(),
            syntax: "".to_owned(),
            width: 0,
            height: 0,
            width_in_pixels: false,
            highlight_brackets: false,
            show_line_numbers: false,
        })],
    );
    let mut doc = core_to_rich(&src);
    let caret = doc.blocks()[0].id();
    let pos = DocPos::top_level(caret, 6);
    let txn = doc
        .build_insert_table_transaction(&pos, 2, 2, false, None)
        .expect("insert table transaction");
    doc.apply(txn);

    let back = rich_to_core(&doc);
    let kinds: Vec<_> = back.anchors.iter().map(|a| a.kind()).collect();
    assert!(
        kinds.contains(&ct_core::AnchorKind::CodeBox),
        "baseline codebox anchor survives: {kinds:?}"
    );
    assert!(
        kinds.contains(&ct_core::AnchorKind::TableHeavy)
            || kinds.contains(&ct_core::AnchorKind::TableLight),
        "new table anchor survives: {kinds:?}"
    );
}

#[test]
fn table_row_column_inserts_and_deletes_roundtrip() {
    let mut doc = core_to_rich(&NodeContent::from_plain_text("hello"));
    let block = doc.blocks()[0].id();
    let pos = DocPos::top_level(block, 5);
    let txn = doc
        .build_insert_table_transaction(&pos, 2, 2, false, None)
        .expect("insert table transaction");
    doc.apply(txn);

    let table_id = doc
        .blocks()
        .iter()
        .find_map(|node| match node.kind() {
            BlockKind::Grid { .. } => Some(node.id()),
            _ => None,
        })
        .expect("grid block");

    let shape = |doc: &RichDocument| {
        let back = rich_to_core(doc);
        let parsed = parse_table(&first_table(&back).text, 0, 0);
        (parsed.rows.len(), parsed.rows[0].len())
    };
    assert_eq!(shape(&doc), (2, 2));

    let insert_row = doc
        .build_grid_transaction(
            &GridCommand::InsertRow {
                target: TableTarget::Table { table_id },
                after: true,
            },
            None,
        )
        .expect("insert row transaction");
    doc.apply(insert_row);
    assert_eq!(shape(&doc), (3, 2));

    let insert_col = doc
        .build_grid_transaction(
            &GridCommand::InsertColumn {
                target: TableTarget::Table { table_id },
                after: true,
            },
            None,
        )
        .expect("insert column transaction");
    doc.apply(insert_col);
    assert_eq!(shape(&doc), (3, 3));

    let delete_row = doc
        .build_grid_transaction(
            &GridCommand::DeleteRows {
                target: TableTarget::Rows {
                    table_id,
                    start: 0,
                    end: 1,
                },
            },
            None,
        )
        .expect("delete row transaction");
    doc.apply(delete_row);
    assert_eq!(shape(&doc), (2, 3));

    let delete_col = doc
        .build_grid_transaction(
            &GridCommand::DeleteColumns {
                target: TableTarget::Columns {
                    table_id,
                    start: 0,
                    end: 1,
                },
            },
            None,
        )
        .expect("delete column transaction");
    doc.apply(delete_col);
    assert_eq!(shape(&doc), (2, 2));
}

// ---------------------------------------------------------------------------
// PNG images
// ---------------------------------------------------------------------------

#[test]
fn png_bytes_and_link_roundtrip() {
    let png = vec![0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];
    let src = content(
        vec![block(vec![plain("before")])],
        vec![AnchoredObject::ImagePng(ImagePng {
            char_offset: 6,
            justification: Justification::Left,
            png: png.clone(),
            link: "node 12 anchor".to_owned(),
        })],
    );

    let back = rich_to_core(&core_to_rich(&src));
    let AnchoredObject::ImagePng(restored) = &back.anchors[0] else {
        panic!("expected png");
    };
    assert_eq!(restored.png, png);
    assert_eq!(restored.link, "node 12 anchor");
}

#[test]
fn png_empty_link_roundtrips_empty_string() {
    let png = vec![1, 2, 3, 4];
    let src = content(
        vec![block(vec![plain("before")])],
        vec![AnchoredObject::ImagePng(ImagePng {
            char_offset: 6,
            justification: Justification::Left,
            png: png.clone(),
            link: String::new(),
        })],
    );

    let back = rich_to_core(&core_to_rich(&src));
    let AnchoredObject::ImagePng(restored) = &back.anchors[0] else {
        panic!("expected png");
    };
    assert_eq!(restored.png, png);
    assert!(restored.link.is_empty());
}

// ---------------------------------------------------------------------------
// Anchors
// ---------------------------------------------------------------------------

#[test]
fn anchor_three_states_roundtrip() {
    for state in [
        AnchorExpandedState::None,
        AnchorExpandedState::Expanded,
        AnchorExpandedState::Collapsed,
    ] {
        let src = content(
            vec![block(vec![plain("a")])],
            vec![AnchoredObject::ImageAnchor(ImageAnchor {
                char_offset: 0,
                justification: Justification::Left,
                anchor_name: "header-1".to_owned(),
                state,
            })],
        );
        let back = rich_to_core(&core_to_rich(&src));
        let AnchoredObject::ImageAnchor(restored) = &back.anchors[0] else {
            panic!("expected anchor");
        };
        assert_eq!(restored.anchor_name, "header-1");
        assert_eq!(restored.state, state);
    }
}

#[test]
fn anchor_empty_name_is_defensive() {
    let src = content(
        vec![block(vec![plain("a")])],
        vec![AnchoredObject::ImageAnchor(ImageAnchor {
            char_offset: 1,
            justification: Justification::Left,
            anchor_name: String::new(),
            state: AnchorExpandedState::Expanded,
        })],
    );

    let back = rich_to_core(&core_to_rich(&src));
    let AnchoredObject::ImageAnchor(restored) = &back.anchors[0] else {
        panic!("expected anchor");
    };
    assert!(restored.anchor_name.is_empty());
    assert_eq!(restored.state, AnchorExpandedState::Expanded);
}

// ---------------------------------------------------------------------------
// Embedded files
// ---------------------------------------------------------------------------

#[test]
fn embedded_file_name_blob_time_roundtrip() {
    let blob = b"binary \x00\x01 payload".to_vec();
    let src = content(
        Vec::new(),
        vec![AnchoredObject::ImageEmbFile(EmbeddedFile {
            char_offset: 0,
            justification: Justification::Left,
            file_name: "report.txt".to_owned(),
            blob: blob.clone(),
            time: 1_700_000_000,
        })],
    );

    let back = rich_to_core(&core_to_rich(&src));
    let AnchoredObject::ImageEmbFile(restored) = &back.anchors[0] else {
        panic!("expected embedded file");
    };
    assert_eq!(restored.file_name, "report.txt");
    assert_eq!(restored.blob, blob);
    assert_eq!(restored.time, 1_700_000_000);
}

#[test]
fn embedded_file_pipe_in_name_and_empty_blob() {
    let src = content(
        Vec::new(),
        vec![AnchoredObject::ImageEmbFile(EmbeddedFile {
            char_offset: 0,
            justification: Justification::Left,
            file_name: "report|final v2.txt".to_owned(),
            blob: Vec::new(),
            time: 42,
        })],
    );

    let back = rich_to_core(&core_to_rich(&src));
    let AnchoredObject::ImageEmbFile(restored) = &back.anchors[0] else {
        panic!("expected embedded file");
    };
    assert_eq!(restored.file_name, "report|final v2.txt");
    assert!(restored.blob.is_empty());
    assert_eq!(restored.time, 42);
}

// ---------------------------------------------------------------------------
// LaTeX
// ---------------------------------------------------------------------------

#[test]
fn latex_source_and_alignment_roundtrip() {
    let src = content(
        Vec::new(),
        vec![AnchoredObject::ImageLatex(ImageLatex {
            char_offset: 0,
            justification: Justification::Center,
            latex: r"\frac{a}{b} + x^2 \cdot \alpha".to_owned(),
        })],
    );

    let back = rich_to_core(&core_to_rich(&src));
    let AnchoredObject::ImageLatex(restored) = &back.anchors[0] else {
        panic!("expected latex");
    };
    assert_eq!(restored.latex, r"\frac{a}{b} + x^2 \cdot \alpha");
    assert_eq!(restored.justification, Justification::Center);
}

// ---------------------------------------------------------------------------
// Links
// ---------------------------------------------------------------------------

#[test]
fn link_span_some_and_none_roundtrip() {
    let mut linked = SpanStyle::plain();
    linked.link = Some("webs https://example.com".to_owned());
    let src = content(
        vec![
            block(vec![TextSpan::new("linked", linked)]),
            block(vec![plain("plain")]),
        ],
        Vec::new(),
    );

    let back = rich_to_core(&core_to_rich(&src));
    assert_eq!(
        back.blocks[0].spans[0].style.link,
        Some("webs https://example.com".to_owned())
    );
    assert_eq!(back.blocks[1].spans[0].style.link, None);
    assert_eq!(back.plain_text(), "linkedplain");
}

// ---------------------------------------------------------------------------
// Defensive / unknown input
// ---------------------------------------------------------------------------

#[test]
fn unknown_block_kind_is_skipped_without_panic() {
    let mut doc = RichDocument::new();
    let id = doc.alloc_block_id();
    doc.push_block(BlockNode::new(
        id,
        BlockKind::Text {
            kind: Arc::from("ct:unknown-kind"),
            data: CustomPayload::empty(),
            content: InlineContent::plain("orphan"),
        },
        BlockStyle::default(),
    ));

    let back = rich_to_core(&doc);
    assert_eq!(back.plain_text(), "orphan");
    assert!(back.anchors.is_empty());
}

#[test]
fn malformed_embfile_block_is_dropped() {
    let mut doc = RichDocument::new();
    let id = doc.alloc_block_id();
    doc.push_block(BlockNode::new(
        id,
        BlockKind::Text {
            kind: Arc::from("ct:embfile"),
            data: CustomPayload::empty(),
            content: InlineContent::plain("ct:embfile|not-a-number|x\n@@@"),
        },
        BlockStyle::default(),
    ));

    let back = rich_to_core(&doc);
    assert!(back.anchors.is_empty());
}

#[test]
fn empty_content_roundtrips() {
    let back = rich_to_core(&core_to_rich(&NodeContent::default()));
    assert_eq!(back.plain_text(), "");
    assert!(back.anchors.is_empty());
}

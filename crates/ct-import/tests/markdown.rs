//! T3.5.3 Markdown importer tests.
#![forbid(unsafe_code)]

mod common;

use ct_core::{AnchoredObject, TextScale, Weight};
use ct_import::{HRULE, import_markdown};

#[test]
fn markdown_fixture_body() {
    let result = import_markdown(&common::fixture("md_testfile.md")).expect("import");
    assert_eq!(result.node_count, 1);
    let id = result
        .document
        .tree
        .children_of(ct_core::NodeId::ROOT)
        .unwrap()[0];
    let entry = result.document.node(id).unwrap();
    assert_eq!(entry.data.name, "md_testfile.md".replace(".md", ""));
    let text = common::plain_text(&result.document, id);
    for expected in [
        "H1",
        "H2",
        "H3",
        "H4",
        "List item 1",
        "List item 2",
        "List item 3",
        "StrikedOuted",
        "Italic",
        "Bold",
    ] {
        assert!(text.contains(expected), "missing {expected} in {text:?}");
    }
    assert!(common::node_scales(&result.document, id).contains(&Some(TextScale::H1)));
    assert_eq!(
        common::node_links(&result.document, id),
        vec!["webs https://google.com".to_owned()]
    );
}

#[test]
fn fenced_code_becomes_codebox() {
    let md = "# Code\n\n```rust\nlet x = 1;\n```\n";
    let path = common::write_tmp("code.md", md);
    let result = import_markdown(&path).expect("import");
    let id = result
        .document
        .tree
        .children_of(ct_core::NodeId::ROOT)
        .unwrap()[0];
    let entry = result.document.node(id).unwrap();
    assert_eq!(entry.content.anchors.len(), 1);
    match &entry.content.anchors[0] {
        AnchoredObject::CodeBox(code) => {
            assert_eq!(code.text, "let x = 1;");
            assert_eq!(code.syntax, "rust");
        }
        other => panic!("expected CodeBox anchor, got {other:?}"),
    }
}

/// M3 regression: `__text__` is Heavy bold (upstream `{"__" ... HEAVY}`), not italic.
#[test]
fn double_underscore_is_heavy_not_italic() {
    let md = "__Bold__";
    let result = import_markdown(&common::write_tmp("under.md", md)).expect("import");
    let id = result
        .document
        .tree
        .children_of(ct_core::NodeId::ROOT)
        .unwrap()[0];
    let spans = common::node_spans(&result.document, id);
    let bold = spans
        .iter()
        .find(|(t, _)| t.contains("Bold"))
        .expect("bold span");
    assert_eq!(bold.1.weight, Some(Weight::Heavy), "lost bold: {spans:?}");
    assert!(!bold.1.italic, "should not be italic: {spans:?}");
}

/// Setext headings: `==` promotes the prior line to H1, `----` to H2.
#[test]
fn setext_headings_are_detected() {
    let md = "Setext One\n=====\nSetext Two\n-----\n";
    let result = import_markdown(&common::write_tmp("setext.md", md)).expect("import");
    let id = result
        .document
        .tree
        .children_of(ct_core::NodeId::ROOT)
        .unwrap()[0];
    let scales = common::node_scales(&result.document, id);
    assert!(
        scales.contains(&Some(TextScale::H1)),
        "missing H1: {scales:?}"
    );
    assert!(
        scales.contains(&Some(TextScale::H2)),
        "missing H2: {scales:?}"
    );
}

/// A bare `-----` line is a plain/setext line, not a horizontal rule; only `***` is.
#[test]
fn dashes_are_not_a_horizontal_rule() {
    let md = "before\n-----\nafter";
    let result = import_markdown(&common::write_tmp("dashes.md", md)).expect("import");
    let id = result
        .document
        .tree
        .children_of(ct_core::NodeId::ROOT)
        .unwrap()[0];
    let plain = common::plain_text(&result.document, id);
    assert!(!plain.contains(HRULE), "unexpected HRULE: {plain:?}");
    assert!(plain.contains("before") && plain.contains("after"));
}

/// A `***` standalone line becomes the horizontal rule text.
#[test]
fn stars_are_a_horizontal_rule() {
    let md = "before\n***\nafter";
    let result = import_markdown(&common::write_tmp("stars.md", md)).expect("import");
    let id = result
        .document
        .tree
        .children_of(ct_core::NodeId::ROOT)
        .unwrap()[0];
    let plain = common::plain_text(&result.document, id);
    assert!(plain.contains(HRULE), "missing HRULE: {plain:?}");
}

/// Degraded markdown tables: cells are trimmed and whitespace-collapsed, joined ` | `.
#[test]
fn degraded_table_cells_are_normalized() {
    let md = "| A   B | x\ty |\n| c | d |";
    let result = import_markdown(&common::write_tmp("table.md", md)).expect("import");
    let id = result
        .document
        .tree
        .children_of(ct_core::NodeId::ROOT)
        .unwrap()[0];
    let plain = common::plain_text(&result.document, id);
    assert!(plain.contains("A B | x y"), "got {plain:?}");
    assert!(plain.contains("c | d"), "got {plain:?}");
}

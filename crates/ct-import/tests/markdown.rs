//! T3.5.3 Markdown importer tests.
#![forbid(unsafe_code)]

mod common;

use ct_core::{AnchoredObject, TextScale};
use ct_import::import_markdown;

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

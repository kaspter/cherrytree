//! T3.5.1 HTML importer tests.
#![forbid(unsafe_code)]

mod common;

use ct_core::TextScale;
use ct_import::{ImportError, import_html};

#[test]
fn html_fixture_headline() {
    let result = import_html(&common::fixture("mimetype_html.html")).expect("import");
    assert_eq!(result.node_count, 1);
    let id = result
        .document
        .tree
        .children_of(ct_core::NodeId::ROOT)
        .unwrap()[0];
    let entry = result.document.node(id).unwrap();
    eprintln!(
        "DEBUG blocks={} text={:?}",
        entry.content.blocks.len(),
        entry.content.plain_text()
    );
    assert_eq!(entry.data.name, "mimetype_html");
    assert_eq!(common::plain_text(&result.document, id), "Foo - bar");
    assert!(common::node_scales(&result.document, id).contains(&Some(TextScale::H1)));
}

#[test]
fn whitespace_collapses_outside_pre() {
    let path = common::write_tmp("ws.html", "<p>A   B\n\tC</p><pre>keep   me</pre>");
    let result = import_html(&path).expect("import");
    let id = result
        .document
        .tree
        .children_of(ct_core::NodeId::ROOT)
        .unwrap()[0];
    let text = common::plain_text(&result.document, id);
    assert!(text.contains("A B C"), "got {text:?}");
    assert!(text.contains("keep   me"), "got {text:?}");
}

#[test]
fn nbsp_keeps_its_count() {
    let path = common::write_tmp("nbsp.html", "<p>A&nbsp;&nbsp;B</p>");
    let result = import_html(&path).expect("import");
    let id = result
        .document
        .tree
        .children_of(ct_core::NodeId::ROOT)
        .unwrap()[0];
    assert_eq!(common::plain_text(&result.document, id), "A  B");
}

#[test]
fn image_is_dropped_without_anchor() {
    let path = common::write_tmp("img.html", "<img src=\"../evil.png\"><p>body</p>");
    let result = import_html(&path).expect("import");
    let id = result
        .document
        .tree
        .children_of(ct_core::NodeId::ROOT)
        .unwrap()[0];
    let entry = result.document.node(id).unwrap();
    assert!(entry.content.anchors.is_empty());
    assert!(result.warnings.iter().any(|w| w.kind == "image_dropped"));
}

#[test]
fn external_link_is_normalized() {
    let path = common::write_tmp("link.html", "<a href=\"https://google.com\">go</a>");
    let result = import_html(&path).expect("import");
    let id = result
        .document
        .tree
        .children_of(ct_core::NodeId::ROOT)
        .unwrap()[0];
    assert_eq!(
        common::node_links(&result.document, id),
        vec!["webs https://google.com".to_owned()]
    );
}

#[test]
fn malformed_utf8_is_decode() {
    use std::io::Write;
    let mut file = tempfile::NamedTempFile::new().expect("temp");
    file.write_all(b"<p>\xff\xfe</p>").expect("write");
    let (_, path) = file.keep().expect("keep");
    let err = import_html(&path).expect_err("must fail");
    assert!(matches!(err, ImportError::Decode { .. }));
}

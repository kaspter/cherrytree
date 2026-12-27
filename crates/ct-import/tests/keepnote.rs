//! T3.5.6 KeepNote importer tests.
#![forbid(unsafe_code)]

mod common;

use ct_core::NodeId;
use ct_import::import_keepnote;

#[test]
fn keepnote_fixture_tree() {
    let result = import_keepnote(&common::fixture("KeepNote")).expect("import");
    assert_eq!(result.node_count, 5);

    let root_names = common::child_names(&result.document, NodeId::ROOT);
    assert_eq!(root_names, vec!["folder2".to_owned(), "toppage".to_owned()]);

    let folder2 = common::child_by_name(&result.document, NodeId::ROOT, "folder2").unwrap();
    assert_eq!(
        common::child_names(&result.document, folder2),
        vec!["folder2-1".to_owned()]
    );

    let folder2_1 = common::child_by_name(&result.document, folder2, "folder2-1").unwrap();
    assert_eq!(
        common::child_names(&result.document, folder2_1),
        vec!["page3".to_owned()]
    );

    let page3 = common::child_by_name(&result.document, folder2_1, "page3").unwrap();
    assert_eq!(
        common::child_names(&result.document, page3),
        vec!["page4".to_owned()]
    );

    let toppage = common::child_by_name(&result.document, NodeId::ROOT, "toppage").unwrap();
    assert_eq!(
        common::plain_text(&result.document, toppage),
        "top page text"
    );

    let page3_node = common::child_by_name(&result.document, folder2_1, "page3").unwrap();
    assert!(common::plain_text(&result.document, page3_node).contains("page3 text"));
    let page4 = common::child_by_name(&result.document, page3, "page4").unwrap();
    assert!(common::plain_text(&result.document, page4).contains("page4 text"));

    // trash / emptyfolder / __NOTEBOOK__ must not appear anywhere.
    let all: Vec<String> = result
        .document
        .tree
        .nodes()
        .map(|(_, e)| e.data.name.clone())
        .collect();
    assert!(!all.iter().any(|n| n == "trashpage"));
    assert!(!all.iter().any(|n| n == "emptyfolder"));
    assert!(!all.iter().any(|n| n == "__NOTEBOOK__"));
}

/// A page.html that cannot be decoded must surface an `unreadable_note` warning
/// instead of being silently skipped.
#[test]
fn unreadable_page_reports_warning_not_silent() {
    let dir = tempfile::tempdir().expect("tmpdir");
    std::fs::create_dir(dir.path().join("broken")).expect("mkdir");
    std::fs::write(dir.path().join("broken/page.html"), b"<p>\xff\xfe</p>").expect("write");
    let result = import_keepnote(dir.path()).expect("import");
    assert_eq!(result.node_count, 0);
    assert!(
        result.warnings.iter().any(|w| w.kind == "unreadable_note"),
        "missing unreadable_note warning: {:?}",
        result.warnings
    );
}

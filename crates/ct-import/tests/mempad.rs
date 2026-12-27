//! T3.5.7 Mempad importer tests.
#![forbid(unsafe_code)]

mod common;

use ct_core::{NodeId, PLAIN_TEXT_SYNTAX};
use ct_import::{ImportError, import_mempad};

#[test]
fn mempad_fixture_tree() {
    let result = import_mempad(&common::fixture("mempad_test.lst")).expect("import");
    assert_eq!(result.node_count, 3);

    let root_names = common::child_names(&result.document, NodeId::ROOT);
    assert_eq!(root_names, vec!["A page".to_owned(), "Second".to_owned()]);

    let a_page = common::child_by_name(&result.document, NodeId::ROOT, "A page").unwrap();
    assert_eq!(
        common::child_names(&result.document, a_page),
        vec!["x".to_owned()]
    );
    assert!(common::plain_text(&result.document, a_page).contains("Some Text"));
    assert_eq!(
        result.document.node(a_page).unwrap().data.syntax,
        PLAIN_TEXT_SYNTAX
    );

    let child = common::child_by_name(&result.document, a_page, "x").unwrap();
    assert_eq!(common::plain_text(&result.document, child), "Q \tA Child");

    let second = common::child_by_name(&result.document, NodeId::ROOT, "Second").unwrap();
    assert_eq!(common::plain_text(&result.document, second), "Some Text2");
}

#[test]
fn truncated_mempad_is_invalid_data() {
    let mut file = tempfile::NamedTempFile::new().expect("temp");
    use std::io::Write;
    // Header pair plus one name segment without its contents segment.
    file.write_all(b"MeMpAd.1\0\0\x01A page").expect("write");
    let err = import_mempad(file.path()).expect_err("must fail");
    assert!(matches!(err, ImportError::InvalidData { .. }));
}

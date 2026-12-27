//! T3.5.2 plain text importer tests.
#![forbid(unsafe_code)]

mod common;

use ct_core::PLAIN_TEXT_SYNTAX;
use ct_import::{ImportError, import_plain_text};

#[test]
fn plain_text_passthrough() {
    let result = import_plain_text(&common::fixture("mimetype_txt.txt")).expect("import");
    assert_eq!(result.node_count, 1);
    let root = result
        .document
        .tree
        .children_of(ct_core::NodeId::ROOT)
        .unwrap();
    let id = root[0];
    let entry = result.document.node(id).expect("node");
    assert_eq!(entry.data.name, "mimetype_txt");
    assert_eq!(entry.data.syntax, PLAIN_TEXT_SYNTAX);
    assert_eq!(
        common::plain_text(&result.document, id).trim_end(),
        "Foo - bar"
    );
}

#[test]
fn bom_utf8_is_stripped() {
    let result = import_plain_text(&common::fixture("bom_utf8.txt")).expect("import");
    let root = result
        .document
        .tree
        .children_of(ct_core::NodeId::ROOT)
        .unwrap();
    let id = root[0];
    assert_eq!(
        common::plain_text(&result.document, id).trim_end(),
        "Привет"
    );
}

#[test]
fn legacy_encoding_bom_rejected_as_decode() {
    for name in [
        "bom_utf16be.txt",
        "bom_utf16le.txt",
        "bom_utf32be.txt",
        "bom_utf32le.txt",
    ] {
        let err = import_plain_text(&common::fixture(name)).expect_err("must fail");
        match err {
            ImportError::Decode { .. } => {}
            other => panic!("expected Decode for {name}, got {other:?}"),
        }
    }
}

#[test]
fn missing_file_is_io_error() {
    let err = import_plain_text(&common::fixture("does_not_exist.txt")).expect_err("must fail");
    assert!(matches!(err, ImportError::Io { .. }));
}

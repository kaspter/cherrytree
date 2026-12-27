//! T3.5.12 NoteCase importer tests.
#![forbid(unsafe_code)]

mod common;

use ct_core::NodeId;
use ct_import::import_notecase;

#[test]
fn notecase_fixture_notes() {
    let result = import_notecase(&common::fixture("notecase_test.html")).expect("import");
    assert_eq!(result.node_count, 2);

    let names = common::child_names(&result.document, NodeId::ROOT);
    assert_eq!(names, vec!["Note 1".to_owned(), "Note 2".to_owned()]);

    let first = common::child_by_name(&result.document, NodeId::ROOT, "Note 1").unwrap();
    assert_eq!(common::plain_text(&result.document, first).trim(), "cc");

    let second = common::child_by_name(&result.document, NodeId::ROOT, "Note 2").unwrap();
    let text = common::plain_text(&result.document, second);
    assert!(text.contains("cc2"));
    assert!(text.contains("bold"));
    assert!(text.contains("italic"));
}

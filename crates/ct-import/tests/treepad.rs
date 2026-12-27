//! T3.5.9 Treepad importer synthetic vectors.
#![forbid(unsafe_code)]

mod common;

use ct_core::NodeId;
use ct_import::import_treepad;

#[test]
fn two_nodes_with_body() {
    let body = concat!(
        "<node>\nFirst\n1\nBody one\n<end node>\n",
        "<node>\nSecond\n1\nBody two\n<end node>\n"
    );
    let result = import_treepad(&common::write_tmp("tree.hjt", body)).expect("import");
    assert_eq!(result.node_count, 2);
    let names = common::child_names(&result.document, NodeId::ROOT);
    assert_eq!(names, vec!["First".to_owned(), "Second".to_owned()]);

    let first = common::child_by_name(&result.document, NodeId::ROOT, "First").unwrap();
    assert_eq!(common::plain_text(&result.document, first), "Body one\n");
    let second = common::child_by_name(&result.document, NodeId::ROOT, "Second").unwrap();
    assert_eq!(common::plain_text(&result.document, second), "Body two\n");
}

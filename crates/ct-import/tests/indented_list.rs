//! T3.5.8 IndentedList importer synthetic vectors.
#![forbid(unsafe_code)]

mod common;

use ct_core::NodeId;
use ct_import::import_indented_list;

#[test]
fn two_level_outline() {
    let result = import_indented_list(&common::write_tmp(
        "indent.txt",
        "Root one\n Sub two\nDeep three\n",
    ))
    .expect("import");
    assert_eq!(result.node_count, 3);
    let root_names = common::child_names(&result.document, NodeId::ROOT);
    assert_eq!(
        root_names,
        vec!["Root one".to_owned(), "Deep three".to_owned()]
    );
    let root_one = common::child_by_name(&result.document, NodeId::ROOT, "Root one").unwrap();
    assert_eq!(
        common::child_names(&result.document, root_one),
        vec!["Sub two".to_owned()]
    );
}

#[test]
fn level_gap_uses_placeholder_node() {
    let result = import_indented_list(&common::write_tmp("gap.txt", "A\n\t\tC\n")).expect("import");
    assert_eq!(result.node_count, 3);
    let a = common::child_by_name(&result.document, NodeId::ROOT, "A").unwrap();
    let children: Vec<NodeId> = result.document.tree.children_of(a).unwrap().to_vec();
    assert_eq!(children.len(), 1);
    let placeholder = result.document.node(children[0]).unwrap();
    assert_eq!(placeholder.data.name, "");
    let c = common::child_by_name(&result.document, children[0], "C").unwrap();
    assert_eq!(result.document.node(c).unwrap().data.name, "C");
    assert!(common::plain_text(&result.document, c).is_empty());
}

#[test]
fn blank_lines_are_ignored() {
    let result =
        import_indented_list(&common::write_tmp("blank.txt", "One\n\n Two\n")).expect("import");
    assert_eq!(result.node_count, 2);
}

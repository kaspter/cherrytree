//! T3.5.5 ZimWiki importer tests.
#![forbid(unsafe_code)]

mod common;

use ct_core::NodeId;
use ct_import::import_zim;

#[test]
fn zim_fixture_tree() {
    let result = import_zim(&common::fixture("ZimWiki")).expect("import");
    assert_eq!(result.node_count, 3);

    let root_names = common::child_names(&result.document, NodeId::ROOT);
    assert_eq!(root_names, vec!["Home".to_owned()]);

    let home = common::child_by_name(&result.document, NodeId::ROOT, "Home").unwrap();
    assert_eq!(
        common::child_names(&result.document, home),
        vec!["Sub_of_home".to_owned()]
    );

    let sub = common::child_by_name(&result.document, home, "Sub_of_home").unwrap();
    assert_eq!(
        common::child_names(&result.document, sub),
        vec!["Yet_another_sub".to_owned()]
    );

    let home_text = common::plain_text(&result.document, home);
    assert!(home_text.contains("List item 1"));
    assert!(home_text.contains("Strike out!"));

    let resolved = format!("node {}", sub.raw());
    assert!(common::node_links(&result.document, home).contains(&resolved));
}

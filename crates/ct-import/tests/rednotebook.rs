//! T3.5.11 RedNotebook importer tests.
#![forbid(unsafe_code)]

mod common;

use ct_core::NodeId;
use ct_import::import_rednotebook;

#[test]
fn rednotebook_fixture_days() {
    let result = import_rednotebook(&common::fixture("rednotebook_data.html")).expect("import");
    assert_eq!(result.node_count, 2);

    let names = common::child_names(&result.document, NodeId::ROOT);
    assert_eq!(
        names,
        vec![
            "Wednesday, 15/07/20".to_owned(),
            "Thursday, 16/07/20".to_owned(),
        ]
    );

    let first =
        common::child_by_name(&result.document, NodeId::ROOT, "Wednesday, 15/07/20").unwrap();
    let first_text = common::plain_text(&result.document, first);
    assert!(first_text.contains("Some Text"));
    assert!(first_text.contains("Italic"));
    assert!(first_text.contains("Bold"));

    let second =
        common::child_by_name(&result.document, NodeId::ROOT, "Thursday, 16/07/20").unwrap();
    assert_eq!(common::plain_text(&result.document, second), "Second day");
}

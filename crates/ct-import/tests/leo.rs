//! T3.5.10 Leo importer tests.
#![forbid(unsafe_code)]

mod common;

use ct_core::NodeId;
use ct_import::{ImportError, import_leo};

#[test]
fn leo_fixture_outline() {
    let result = import_leo(&common::fixture("leo_test.leo")).expect("import");
    assert_eq!(result.node_count, 80);

    let startup = common::find_by_name(&result.document, NodeId::ROOT, "Startup").expect("Startup");
    assert!(
        common::child_by_name(&result.document, startup, "@button make-sphinx").is_some(),
        "Startup is missing its child node"
    );

    let cheat = common::find_by_name(&result.document, NodeId::ROOT, "===== Leo's cheat sheet")
        .expect("cheat sheet root");
    assert_ne!(startup, cheat);
}

#[test]
fn malformed_leo_xml_is_invalid_data() {
    use std::io::Write;
    let mut file = tempfile::NamedTempFile::new().expect("temp");
    file.write_all(b"<leo_file><vnodes><v t=\"x\"></vnodes>")
        .expect("write");
    let (_, path) = file.keep().expect("keep");
    let err = import_leo(&path).expect_err("must fail");
    assert!(matches!(err, ImportError::InvalidData { .. }));
}

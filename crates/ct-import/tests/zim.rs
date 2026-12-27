//! T3.5.5 ZimWiki importer tests.
#![forbid(unsafe_code)]

mod common;

use ct_core::{NodeId, TextScale};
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

/// M4 regression: heading count = 5 − n_eq: 2 → H3, 3 → H2, 4 → H1, ≥5 plain text.
#[test]
fn heading_levels_map_according_to_upstream() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let body = concat!(
        "Content-Type: text/x-zim-wiki\n",
        "Creation-Date: 2020-01-01T00:00:00\n",
        "\n",
        "== H3 two\n",
        "=== H2 three\n",
        "==== H1 four\n",
        "===== H five\n",
        "====== H six\n",
    );
    std::fs::write(dir.path().join("notes.txt"), body).expect("write");
    let result = import_zim(dir.path()).expect("import");
    let id = result.document.tree.children_of(NodeId::ROOT).unwrap()[0];
    let scales = common::node_scales(&result.document, id);
    assert!(
        scales.contains(&Some(TextScale::H3)),
        "missing H3: {scales:?}"
    );
    assert!(
        scales.contains(&Some(TextScale::H2)),
        "missing H2: {scales:?}"
    );
    assert!(
        scales.contains(&Some(TextScale::H1)),
        "missing H1: {scales:?}"
    );
    let plain = common::plain_text(&result.document, id);
    assert!(plain.contains("H five"), "lost five: {plain:?}");
    assert!(plain.contains("H six"), "lost six: {plain:?}");
    // The ≥5 `=` runs fall back to plain spans (scale None).
    let plain_spans = common::node_spans(&result.document, id);
    for (t, style) in &plain_spans {
        if t.contains("H five") || t.contains("H six") {
            assert!(
                style.scale.is_none(),
                "{t:?} wrongly scaled: {plain_spans:?}"
            );
        }
    }
}

/// An unresolved internal link produces an `unresolved_internal_link` warning.
#[test]
fn dangling_internal_link_warns() {
    let dir = tempfile::tempdir().expect("tmpdir");
    std::fs::write(
        dir.path().join("notes.txt"),
        "Creation-Date: 2020-01-01\n\n[[NoSuchNode]]\n",
    )
    .expect("write");
    let result = import_zim(dir.path()).expect("import");
    assert!(
        result
            .warnings
            .iter()
            .any(|w| w.kind == "unresolved_internal_link"),
        "missing unresolved_internal_link warning: {:?}",
        result.warnings
    );
}

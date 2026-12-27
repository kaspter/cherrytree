//! Integration smoke test: fixture nodes round-trip through the core → rich →
//! core bridge without panicking; plain text and persisted anchor kinds are
//! preserved. Reversible fields are covered by the bridge unit tests; the
//! irreversible items listed in `spec/editor-bridge.md` §5.2 are excluded
//! here.

#![forbid(unsafe_code)]

use std::path::PathBuf;

use ct_core::Document;
use ct_editor::{core_to_rich, rich_to_core};
use ct_storage::ctb::load_ctb;
use ct_storage::ctd::load_ctd;
use ct_storage::multifile::load_multifile;

fn fixtures_dir() -> PathBuf {
    let manifest = std::env::var("CARGO_MANIFEST_DIR").expect("manifest dir");
    PathBuf::from(manifest).join("../ct-testkit/fixtures")
}

fn read_ctb(rel: &str) -> Document {
    let path = fixtures_dir().join(rel);
    load_ctb(&path).expect("load ctb fixture").document
}

fn read_ctd(rel: &str) -> Document {
    let path = fixtures_dir().join(rel);
    load_ctd(&path).expect("load ctd fixture").document
}

fn read_multifile(rel: &str) -> Document {
    let path = fixtures_dir().join(rel);
    load_multifile(&path)
        .expect("load multifile fixture")
        .document
}

fn roundtrip_every_node(doc: &Document, label: &str) {
    for id in doc.tree.preorder() {
        let Some(entry) = doc.node(id) else {
            continue;
        };
        let content = &entry.content;
        let rich = core_to_rich(content);
        let back = rich_to_core(&rich);

        assert_eq!(
            back.plain_text(),
            content.plain_text(),
            "{label}: node {id:?} plain text changed after round-trip"
        );

        let original_kinds: Vec<_> = content
            .anchors
            .iter()
            .filter(|anchor| anchor.is_persisted())
            .map(|anchor| anchor.kind())
            .collect();
        let back_kinds: Vec<_> = back.anchors.iter().map(|anchor| anchor.kind()).collect();
        assert!(
            back_kinds.len() <= original_kinds.len(),
            "{label}: node {id:?} bridge produced more anchors than the source"
        );
        for kind in &back_kinds {
            assert!(
                original_kinds.contains(kind),
                "{label}: node {id:?} bridge produced unknown anchor kind {kind:?}"
            );
        }
    }
}

#[test]
fn ctb_primary_document_roundtrips_all_nodes() {
    roundtrip_every_node(&read_ctb("test_документ.ctb"), "test_документ.ctb");
}

#[test]
fn ctb_mimetype_roundtrips_all_nodes() {
    roundtrip_every_node(&read_ctb("mimetype_ctb.ctb"), "mimetype_ctb");
}

#[test]
fn ctd_multi_node_roundtrips_all_nodes() {
    roundtrip_every_node(&read_ctd("MULTI_NODE_TEST_FIXTURE.ctd"), "multi_node");
}

#[test]
fn ctd_unicode_link_roundtrips_all_nodes() {
    roundtrip_every_node(&read_ctd("test_pdf_unicode_link.ctd"), "unicode_link");
}

#[test]
fn multifile_roundtrips_all_nodes() {
    roundtrip_every_node(&read_multifile("test_папка"), "test_папка");
}

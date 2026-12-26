//! Fixture roundtrip model-level sanity assertions (spec T2.4 §5.3, §9.1 row 1).
//!
//! The full projection-based semantic comparison and the generated property
//! loop live in the `ct-testkit roundtrip` harness. This integration test
//! exercises the public ct-storage read/write APIs directly: each selected
//! fixture is loaded, re-saved in its own format into a fresh temp directory,
//! reloaded, and the two model snapshots (preorder, bookmark count, per-node
//! anchor count) are compared. Saved bytes are never compared.
//!
//! The full fixture matrix (including the encrypted `.ctx` fixture and its
//! normalized anchor offsets) is asserted by the `ct-testkit roundtrip`
//! harness; this file covers representative direct-API fixtures (ctb/ctd/ctz/
//! multifile).

#![forbid(unsafe_code)]

use std::path::PathBuf;

use ct_core::{Document, NodeId};
use ct_storage::crypt::{load_encrypted, save_encrypted};
use ct_storage::ctb::{load_ctb, save_ctb};
use ct_storage::ctd::{load_ctd, save_ctd};
use ct_storage::multifile::{load_multifile, save_multifile};

const TEST_PASSWORD: &str = "7zr";

/// Snapshot of the parts a storage roundtrip must preserve (spec §4.3).
struct Snapshot {
    preorder: Vec<NodeId>,
    bookmarks: usize,
    anchor_counts: Vec<(NodeId, usize)>,
}

fn snapshot(doc: &Document) -> Snapshot {
    let anchor_counts = doc
        .tree
        .nodes()
        .map(|(id, entry)| (id, entry.content.anchors.len()))
        .collect();
    Snapshot {
        preorder: doc.tree.preorder(),
        bookmarks: doc.bookmarks.len(),
        anchor_counts,
    }
}

fn fixtures_dir() -> PathBuf {
    let manifest = std::env::var("CARGO_MANIFEST_DIR").expect("manifest dir");
    PathBuf::from(manifest).join("../ct-testkit/fixtures")
}

#[derive(Clone, Copy)]
enum FixtureKind {
    Ctb,
    Ctd,
    Ctz,
    Multifile,
}

fn load_source(rel: &str, kind: FixtureKind) -> Document {
    let path = fixtures_dir().join(rel);
    match kind {
        FixtureKind::Ctb => load_ctb(&path).expect("load ctb fixture").document,
        FixtureKind::Ctd => load_ctd(&path).expect("load ctd fixture").document,
        FixtureKind::Ctz => {
            load_encrypted(&path, TEST_PASSWORD)
                .expect("load ctz fixture")
                .document
        }
        FixtureKind::Multifile => {
            load_multifile(&path)
                .expect("load multifile fixture")
                .document
        }
    }
}

fn save_and_reload(source: &Document, kind: FixtureKind, dir: &std::path::Path) -> Document {
    match kind {
        FixtureKind::Ctb => {
            let target = dir.join("roundtrip.ctb");
            save_ctb(&target, source).expect("save ctb");
            load_ctb(&target).expect("reload ctb").document
        }
        FixtureKind::Ctd => {
            let target = dir.join("roundtrip.ctd");
            save_ctd(&target, source).expect("save ctd");
            load_ctd(&target).expect("reload ctd").document
        }
        FixtureKind::Ctz => {
            let target = dir.join("roundtrip.ctz");
            save_encrypted(&target, source, TEST_PASSWORD).expect("save ctz");
            load_encrypted(&target, TEST_PASSWORD)
                .expect("reload ctz")
                .document
        }
        FixtureKind::Multifile => {
            let target = dir.join("roundtrip");
            save_multifile(&target, source).expect("save multifile");
            load_multifile(&target).expect("reload multifile").document
        }
    }
}

fn assert_fixture_roundtrip(rel: &str, kind: FixtureKind) {
    let source = load_source(rel, kind);
    let temp = tempfile::tempdir().expect("temp dir");
    let back = save_and_reload(&source, kind, temp.path());

    let before = snapshot(&source);
    let after = snapshot(&back);
    assert_eq!(
        before.preorder, after.preorder,
        "{rel}: preorder must match"
    );
    assert_eq!(
        before.bookmarks, after.bookmarks,
        "{rel}: bookmark count must match"
    );
    assert_eq!(
        before.anchor_counts, after.anchor_counts,
        "{rel}: per-node anchor counts must match"
    );
}

#[test]
fn ctb_fixture_roundtrip_preserves_tree_and_anchors() {
    assert_fixture_roundtrip("mimetype_ctb.ctb", FixtureKind::Ctb);
}

#[test]
fn ctd_fixture_roundtrip_preserves_tree_and_anchors() {
    assert_fixture_roundtrip("test_pdf_unicode_link.ctd", FixtureKind::Ctd);
}

#[test]
fn ctz_fixture_roundtrip_preserves_tree_and_anchors() {
    assert_fixture_roundtrip("7zr.ctz", FixtureKind::Ctz);
}

#[test]
fn multifile_fixture_roundtrip_preserves_tree_and_anchors() {
    assert_fixture_roundtrip("test_папка", FixtureKind::Multifile);
}

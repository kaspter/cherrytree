//! Integration smoke test: every node of representative fixtures must build a
//! render snapshot without panicking (spec §8.2).
//!
//! These tests exercise the full core → render model → gpui-rich pipeline in a
//! headless context (no GPUI window). They do not assert pixel-perfect output;
//! rendering走查 is recorded in `docs/rust/reports/T4.3.md`.

#![forbid(unsafe_code)]

use std::path::PathBuf;

use ct_core::Document;
use ct_editor::render::builder::build_document;
use ct_storage::ctb::load_ctb;
use ct_storage::ctd::load_ctd;
use ct_storage::multifile::load_multifile;

fn fixtures_dir() -> PathBuf {
    let manifest = std::env::var("CARGO_MANIFEST_DIR").expect("manifest dir");
    PathBuf::from(manifest).join("../ct-testkit/fixtures")
}

fn render_every_node(doc: &Document, label: &str) {
    for id in doc.tree.preorder() {
        let snapshot = build_document(doc, id);
        assert!(
            snapshot.is_some(),
            "{label}: node {id:?} produced no render snapshot"
        );
    }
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

#[test]
fn ctb_mimetype_renders_all_nodes() {
    render_every_node(&read_ctb("mimetype_ctb.ctb"), "mimetype_ctb");
}

#[test]
fn ctb_primary_document_renders_all_nodes() {
    render_every_node(&read_ctb("test_документ.ctb"), "test_документ.ctb");
}

#[test]
fn ctd_multi_node_renders_all_nodes() {
    render_every_node(&read_ctd("MULTI_NODE_TEST_FIXTURE.ctd"), "multi_node");
}

#[test]
fn ctd_unicode_link_renders_all_nodes() {
    render_every_node(&read_ctd("test_pdf_unicode_link.ctd"), "unicode_link");
}

#[test]
fn multifile_renders_all_nodes() {
    render_every_node(&read_multifile("test_папка"), "test_папка");
}

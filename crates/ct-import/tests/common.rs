//! Shared test helpers for the T3.5 importer integration tests.
#![forbid(unsafe_code)]
#![allow(dead_code)]

use std::path::PathBuf;

use ct_core::{Document, NodeId, SpanStyle};

/// Resolve a path under the shared read-only fixtures directory.
pub fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("ct-testkit")
        .join("fixtures")
        .join(name)
}

/// Find a direct child of `parent` by exact node name.
pub fn child_by_name(doc: &Document, parent: NodeId, name: &str) -> Option<NodeId> {
    let children = doc.tree.children_of(parent).expect("children exist");
    children
        .iter()
        .copied()
        .find(|&id| doc.node(id).expect("node exists").data.name == name)
}

/// Recursively find a node by exact name anywhere under `parent`.
pub fn find_by_name(doc: &Document, parent: NodeId, name: &str) -> Option<NodeId> {
    let children = doc.tree.children_of(parent).expect("children exist");
    for &id in children {
        let entry = doc.node(id).expect("node exists");
        if entry.data.name == name {
            return Some(id);
        }
        if let Some(found) = find_by_name(doc, id, name) {
            return Some(found);
        }
    }
    None
}

/// Ordered direct child names of `parent`.
pub fn child_names(doc: &Document, parent: NodeId) -> Vec<String> {
    doc.tree
        .children_of(parent)
        .expect("children exist")
        .iter()
        .map(|&id| doc.node(id).expect("node exists").data.name.clone())
        .collect()
}

/// Concatenated plain text of the node.
pub fn plain_text(doc: &Document, id: NodeId) -> String {
    doc.node(id).expect("node exists").content.plain_text()
}

/// Collect all span links in the node, in block/span order.
pub fn node_links(doc: &Document, id: NodeId) -> Vec<String> {
    let entry = doc.node(id).expect("node exists");
    entry
        .content
        .blocks
        .iter()
        .flat_map(|b| b.spans.iter())
        .filter_map(|s| s.style.link.clone())
        .collect()
}

/// Collect all span scales in the node.
pub fn node_scales(doc: &Document, id: NodeId) -> Vec<Option<ct_core::TextScale>> {
    let entry = doc.node(id).expect("node exists");
    entry
        .content
        .blocks
        .iter()
        .flat_map(|b| b.spans.iter())
        .map(|s| s.style.scale)
        .collect()
}

/// Collect all (span text, style) pairs in the node, in block/span order.
pub fn node_spans(doc: &Document, id: NodeId) -> Vec<(String, SpanStyle)> {
    let entry = doc.node(id).expect("node exists");
    entry
        .content
        .blocks
        .iter()
        .flat_map(|b| b.spans.iter())
        .map(|s| (s.text.clone(), s.style.clone()))
        .collect()
}

/// Persist an in-memory string to a temp file and return its path.
pub fn write_tmp(name: &str, body: &str) -> PathBuf {
    use std::io::Write;
    let mut file = tempfile::NamedTempFile::with_prefix(name).expect("temp file");
    file.write_all(body.as_bytes()).expect("write");
    let (_, path) = file.keep().expect("keep temp file");
    path
}

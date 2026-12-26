//! N8 write-side negative contracts (spec T2.4 §7.2, §5.1 invariants).
//!
//! Every invalid model must be rejected by the public write API with the
//! corresponding error variant, without panicking or silently persisting a
//! degraded document. The `.ctd` writer has explicit variant names; the
//! `.ctb` and multifile writers are checked with the same invariant, accepting
//! their propagated error envelopes.

#![forbid(unsafe_code)]

use ct_core::{
    AnchoredObject, Block, CodeBox, Document, Justification, LinkObject, NodeContent, NodeData,
    NodeId, Table, TextSpan,
};
use ct_storage::ctd::{CtdWriteError, render_ctd};
use ct_storage::multifile::save_multifile;

fn plain_doc(name: &str, text: &str) -> Document {
    let mut doc = Document::new();
    doc.create_node(
        NodeId::ROOT,
        NodeData::new(name),
        NodeContent::from_plain_text(text),
    )
    .expect("create node");
    doc
}

fn codebox(offset: usize) -> AnchoredObject {
    AnchoredObject::CodeBox(CodeBox {
        char_offset: offset,
        justification: Justification::Left,
        text: "print(1)".to_owned(),
        syntax: "plain-text".to_owned(),
        width: 200,
        height: 100,
        width_in_pixels: true,
        highlight_brackets: false,
        show_line_numbers: false,
    })
}

#[test]
fn roundtrip_rejects_dangling_shared_master() {
    let mut doc = plain_doc("A", "alpha");
    let b = doc
        .create_node(
            NodeId::ROOT,
            NodeData::new("B"),
            NodeContent::from_plain_text("beta"),
        )
        .expect("create B");
    doc.node_mut(b).unwrap().shared_master_id = Some(NodeId::new(99));

    let err = render_ctd(&doc).expect_err("missing master must be rejected");
    assert!(
        matches!(err, CtdWriteError::MissingMaster { node_id, master_id } if master_id == 99 && node_id == b.raw()),
        "expected MissingMaster for node {b:?}, got {err:?}"
    );

    let temp = tempfile::tempdir().expect("temp dir");
    let multi_err = save_multifile(temp.path().join("store"), &doc)
        .expect_err("multifile must reject dangling master");
    assert!(
        matches!(
            multi_err,
            ct_storage::multifile::MultifileWriteError::MissingMaster { .. }
        ),
        "expected multifile MissingMaster, got {multi_err:?}"
    );
}

#[test]
fn roundtrip_rejects_shared_master_cycle() {
    let mut doc = plain_doc("A", "alpha");
    let a = doc
        .create_node(
            NodeId::ROOT,
            NodeData::new("A2"),
            NodeContent::from_plain_text("a2"),
        )
        .expect("create A2");
    let b = doc
        .create_node(
            NodeId::ROOT,
            NodeData::new("B"),
            NodeContent::from_plain_text("beta"),
        )
        .expect("create B");
    doc.node_mut(a).unwrap().shared_master_id = Some(b);
    doc.node_mut(b).unwrap().shared_master_id = Some(a);

    let err = render_ctd(&doc).expect_err("shared cycle must be rejected");
    assert!(
        matches!(err, CtdWriteError::SharedMasterCycle(id) if id == a.raw() || id == b.raw()),
        "expected SharedMasterCycle, got {err:?}"
    );
}

#[test]
fn roundtrip_rejects_anchor_offset_out_of_range() {
    let content = NodeContent::from_parts(
        vec![Block::new(None, vec![TextSpan::plain("ab")])],
        vec![codebox(5)],
    );
    let mut doc = Document::new();
    doc.create_node(NodeId::ROOT, NodeData::new("node"), content)
        .expect("create node");

    let err = render_ctd(&doc).expect_err("out-of-range offset must be rejected");
    assert!(
        matches!(err, CtdWriteError::InvalidAnchorOffset { offset, text_len, .. } if offset == 5 && text_len == 2),
        "expected InvalidAnchorOffset, got {err:?}"
    );
}

#[test]
fn roundtrip_rejects_cellless_table() {
    let table = Table {
        char_offset: 0,
        justification: Justification::Left,
        text: "<table/>".to_owned(),
        col_min: 40,
        col_max: 105,
    };
    let content = NodeContent::from_parts(
        vec![Block::new(None, vec![TextSpan::plain("ab")])],
        vec![AnchoredObject::TableHeavy(table)],
    );
    let mut doc = Document::new();
    doc.create_node(NodeId::ROOT, NodeData::new("node"), content)
        .expect("create node");

    let err = render_ctd(&doc).expect_err("invalid table must be rejected");
    assert!(
        matches!(err, CtdWriteError::InvalidTable { .. }),
        "expected InvalidTable, got {err:?}"
    );
}

#[test]
fn roundtrip_rejects_transient_link() {
    let content = NodeContent::from_parts(
        vec![Block::new(None, vec![TextSpan::plain("ab")])],
        vec![AnchoredObject::Link(LinkObject {
            char_offset: 0,
            justification: Justification::Left,
            target: "node 4".to_owned(),
        })],
    );
    let mut doc = Document::new();
    doc.create_node(NodeId::ROOT, NodeData::new("node"), content)
        .expect("create node");

    let err = render_ctd(&doc).expect_err("transient link must be rejected");
    assert!(
        matches!(err, CtdWriteError::Unsupported(_)),
        "expected Unsupported(link), got {err:?}"
    );
}

#[test]
fn roundtrip_rejects_illegal_control_character() {
    let doc = plain_doc("\u{0001}", "text");

    let err = render_ctd(&doc).expect_err("illegal C0 control char must be rejected");
    assert!(
        matches!(err, CtdWriteError::InvalidControlChar { codepoint, .. } if codepoint == 0x0001),
        "expected InvalidControlChar U+0001, got {err:?}"
    );
}

#[test]
fn roundtrip_ctb_rejects_invalid_document() {
    // Out-of-range anchor offset is an invalid document for the ctb writer too.
    let content = NodeContent::from_parts(
        vec![Block::new(None, vec![TextSpan::plain("ab")])],
        vec![codebox(99)],
    );
    let mut doc = Document::new();
    doc.create_node(NodeId::ROOT, NodeData::new("node"), content)
        .expect("create node");

    let temp = tempfile::tempdir().expect("temp dir");
    let err = ct_storage::ctb::save_ctb(temp.path().join("bad.ctb"), &doc)
        .expect_err("ctb writer must reject out-of-range offset");
    assert!(err.to_string().contains("invalid document") || err.to_string().contains("offset"));
}

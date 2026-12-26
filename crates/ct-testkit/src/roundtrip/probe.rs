//! F-01 / F-02 explicit probes and H-02 tamper-detection regression tests.
//!
//! These are regression probes, not property-roundtrip cases. The F-01/F-02
//! probes originally pinned the transitional writer/reader defects recorded by
//! the T2.1 C review (spec §6.1, §6.2); those were root-caused and fixed by
//! `agent/fix-ctb-norm` (commit `e1f2c33f`, merged to reimpl as `f9c05d77`),
//! which parses ctb rich text back to blocks/spans and normalizes anchor
//! offsets on read. The probes now assert the fixed roundtrip behavior; the
//! historical exposure and fix are recorded in `reports/T2.4.md` §5. The
//! H-02 tests pin truth-independent tamper detection (spec §7.2). They must
//! not skip, rewrite or force `storage_kind` around a real product defect.

use ct_core::{
    AnchoredObject, Block, CodeBox, Document, Justification, NodeContent, NodeData, NodeId,
    RICH_TEXT_SYNTAX, StorageKind, TextSpan,
};
use ct_storage::crypt::{load_encrypted, save_encrypted};
use ct_storage::ctb::{load_ctb, save_ctb};
use ct_storage::ctd::load_ctd;
use serde_json::Value;

use crate::unify::project_document;

const PROBE_PASSWORD: &str = "7zr";

fn plain_doc(text: &str, syntax: &str) -> Document {
    let mut doc = Document::new();
    let mut data = NodeData::new("probe");
    data.syntax = syntax.to_owned();
    let content = NodeContent::from_parts(
        vec![Block::new(None, vec![TextSpan::plain(text)])],
        Vec::new(),
    );
    doc.create_node(NodeId::ROOT, data, content).unwrap();
    doc
}

fn anchor_codebox(offset: usize, text: &str) -> AnchoredObject {
    AnchoredObject::CodeBox(CodeBox {
        char_offset: offset,
        justification: Justification::Left,
        text: text.to_owned(),
        syntax: "plain-text".to_owned(),
        width: 100,
        height: 50,
        width_in_pixels: true,
        highlight_brackets: false,
        show_line_numbers: false,
    })
}

// ---------------------------------------------------------------------------
// F-01: ctb placeholder heuristic (spec §6.1, C review P1/P2)
// ---------------------------------------------------------------------------

/// P1 (fixed): a rich-syntax node carrying exactly one plain span roundtrips
/// verbatim through the ctb loop. Previously the transitional placeholder
/// bridge re-rendered the markup and lost the original words (F-01 exposure,
/// T2.1 C review); the ctb reader now parses the markup back to blocks/spans
/// (`fix-ctb-norm` `e1f2c33f`).
#[test]
fn f01_rich_single_plain_span_roundtrips_verbatim() {
    let tmp = std::env::temp_dir().join("ct-t24-f01-p1.ctb");
    let _ = std::fs::remove_file(&tmp);
    let doc = plain_doc("hello plain world", RICH_TEXT_SYNTAX);
    save_ctb(&tmp, &doc).expect("save rich ctb");
    let back = load_ctb(&tmp).expect("reload");
    let loaded = back
        .document
        .node(NodeId::new(1))
        .unwrap()
        .content
        .plain_text();
    assert_eq!(
        loaded, "hello plain world",
        "F-01 single plain span must survive verbatim after normalization"
    );
    let _ = std::fs::remove_file(&tmp);
}

/// P2 (fixed): a rich-syntax single plain span containing `& < > "` saves
/// cleanly and roundtrips its text. Previously it reached the markup bridge and
/// failed XML parsing (F-01 exposure, T2.1 C review); the reader now parses
/// the markup back to blocks/spans and the escaped characters survive.
#[test]
fn f01_special_characters_roundtrip_ok() {
    let tmp = std::env::temp_dir().join("ct-t24-f01-p2.ctb");
    let _ = std::fs::remove_file(&tmp);
    let doc = plain_doc("a < b & \"c\"", RICH_TEXT_SYNTAX);
    let result = save_ctb(&tmp, &doc);
    assert!(
        result.is_ok(),
        "F-01 special-character span must persist without a markup error: {result:?}"
    );
    let back = load_ctb(&tmp).expect("reload");
    let loaded = back
        .document
        .node(NodeId::new(1))
        .unwrap()
        .content
        .plain_text();
    assert_eq!(loaded, "a < b & \"c\"");
    let _ = std::fs::remove_file(&tmp);
}

/// A plain-text node (`plain-text` syntax) keeps its text through the ctb loop:
/// this is the legitimate shape the property loop relies on.
#[test]
fn plain_text_node_roundtrips_ctb() {
    let tmp = std::env::temp_dir().join("ct-t24-plain.ctb");
    let _ = std::fs::remove_file(&tmp);
    let doc = plain_doc("alpha < b & \"c\" 中文 😀", "plain-text");
    save_ctb(&tmp, &doc).expect("save plain ctb");
    let back = load_ctb(&tmp).expect("reload");
    let loaded = back
        .document
        .node(NodeId::new(1))
        .unwrap()
        .content
        .plain_text();
    assert_eq!(loaded, "alpha < b & \"c\" 中文 😀");
    let _ = std::fs::remove_file(&tmp);
}

// ---------------------------------------------------------------------------
// F-02: offset bridge provenance (spec §6.2, C review P4/P8)
// ---------------------------------------------------------------------------

/// P4: a `Ctb`-provenance document is a legacy projection: offsets are written
/// back unchanged and survive the reload.
#[test]
fn f02_ctb_source_offsets_preserved() {
    let tmp = std::env::temp_dir().join("ct-t24-f02-p4.ctb");
    let _ = std::fs::remove_file(&tmp);
    let mut doc = Document::new();
    let mut content = NodeContent::from_plain_text("hello world");
    content.anchors = vec![anchor_codebox(2, "a"), anchor_codebox(7, "b")];
    doc.storage_kind = Some(StorageKind::Ctb);
    doc.create_node(NodeId::ROOT, NodeData::new("probe"), content)
        .unwrap();
    save_ctb(&tmp, &doc).expect("legacy ctb save");
    let back = load_ctb(&tmp).expect("reload");
    let anchors = &back.document.node(NodeId::new(1)).unwrap().content.anchors;
    let offsets: Vec<usize> = anchors.iter().map(|a| a.char_offset()).collect();
    assert_eq!(offsets, vec![2, 7]);
    let _ = std::fs::remove_file(&tmp);
}

/// P8: a non-`Ctb` document whose anchor overflows the node text length is
/// rejected by the non-bridged validation path.
#[test]
fn f02_non_ctb_overbound_offset_is_rejected() {
    let tmp = std::env::temp_dir().join("ct-t24-f02-p8.ctb");
    let _ = std::fs::remove_file(&tmp);
    let mut doc = Document::new();
    let mut content = NodeContent::from_plain_text("abc");
    content.anchors = vec![anchor_codebox(5, "overflow")];
    doc.storage_kind = Some(StorageKind::Ctd);
    doc.create_node(NodeId::ROOT, NodeData::new("probe"), content)
        .unwrap();
    let result = save_ctb(&tmp, &doc);
    assert!(result.is_err(), "overbound offset must be rejected");
    let _ = std::fs::remove_file(&tmp);
}

/// Cross-source (fixed): a `Ctd`-provenance document written through the ctb
/// path applies `R_k = O_k + k` on write; the normalized ctb reader subtracts
/// the anchor index back (`O_k = R_k.saturating_sub(k)`), so offsets survive
/// intact. Previously the reader kept the raw value and the second anchor
/// drifted 7 → 8 (F-02 exposure, T2.1 C review); fixed by `fix-ctb-norm`
/// `e1f2c33f`.
#[test]
fn f02_cross_source_offsets_preserved_after_normalization() {
    let tmp = std::env::temp_dir().join("ct-t24-f02-cross.ctb");
    let _ = std::fs::remove_file(&tmp);
    let mut doc = Document::new();
    let mut content = NodeContent::from_plain_text("hello world");
    content.anchors = vec![anchor_codebox(2, "a"), anchor_codebox(7, "b")];
    doc.storage_kind = Some(StorageKind::Ctd);
    doc.create_node(NodeId::ROOT, NodeData::new("probe"), content)
        .unwrap();
    save_ctb(&tmp, &doc).expect("cross-source save");
    let back = load_ctb(&tmp).expect("reload");
    let anchors = &back.document.node(NodeId::new(1)).unwrap().content.anchors;
    let offsets: Vec<usize> = anchors.iter().map(|a| a.char_offset()).collect();
    // The reader normalizes raw offsets back to the original O_k; no drift.
    assert_eq!(
        offsets,
        vec![2, 7],
        "F-02 cross-source offsets must survive after reader normalization"
    );
    let _ = std::fs::remove_file(&tmp);
}

// ---------------------------------------------------------------------------
// H-02: tamper detection on the canonical projection (spec §7.2 N1–N7)
// ---------------------------------------------------------------------------

fn project_fixture_ctd() -> Value {
    let path = crate::resolve_fixture("test_документ.ctd");
    let loaded = load_ctd(&path).expect("fixture loads");
    project_document(&loaded.document, "ctd", false)
}

fn diff_one(truth: &Value, mutated: &Value) -> Vec<crate::compare::Difference> {
    let mut differences = Vec::new();
    crate::compare::diff_values("", truth, mutated, &mut differences);
    differences
}

#[test]
fn h02_n1_blob_hash_and_len_tamper_detected() {
    let truth = project_fixture_ctd();
    let Some(png_index) = truth["images"]
        .as_array()
        .expect("images present")
        .iter()
        .position(|image| image["kind"] == "png")
    else {
        return;
    };
    let original_len = truth["images"].as_array().unwrap()[png_index]["blob_len"]
        .as_i64()
        .unwrap();

    let mut mutated = truth.clone();
    mutated["images"].as_array_mut().unwrap()[png_index]["blob_sha256"] =
        Value::String("deadbeef".to_owned());
    let differences = diff_one(&truth, &mutated);
    assert!(
        differences
            .iter()
            .any(|d| d.pointer.contains("blob_sha256")),
        "blob hash tamper must be detected: {differences:?}"
    );

    let mut mutated_len = truth.clone();
    mutated_len["images"].as_array_mut().unwrap()[png_index]["blob_len"] =
        Value::from(original_len + 1);
    let differences = diff_one(&truth, &mutated_len);
    assert!(
        differences.iter().any(|d| d.pointer.contains("blob_len")),
        "blob length tamper must be detected: {differences:?}"
    );
}

#[test]
fn h02_n2_offset_tamper_detected() {
    let truth = project_fixture_ctd();
    let mut mutated = truth.clone();
    let slot = mutated["codeboxes"]
        .as_array_mut()
        .unwrap()
        .first_mut()
        .unwrap();
    slot["offset"] = Value::from(slot["offset"].as_i64().unwrap() + 1);
    let differences = diff_one(&truth, &mutated);
    assert!(
        differences.iter().any(|d| d.pointer.contains("offset")),
        "anchor offset tamper must be detected: {differences:?}"
    );
}

#[test]
fn h02_n3_is_light_tamper_detected() {
    let truth = project_fixture_ctd();
    let Some(index) = truth["grids"]
        .as_array()
        .unwrap()
        .iter()
        .position(|g| g["is_light"].is_boolean())
    else {
        return;
    };
    let mut mutated = truth.clone();
    mutated["grids"].as_array_mut().unwrap()[index]["is_light"] = Value::Bool(
        !mutated["grids"].as_array().unwrap()[index]["is_light"]
            .as_bool()
            .unwrap(),
    );
    let differences = diff_one(&truth, &mutated);
    assert!(
        differences.iter().any(|d| d.pointer.contains("is_light")),
        "is_light tamper must be detected: {differences:?}"
    );
}

#[test]
fn h02_n4_bookmark_tamper_detected() {
    let truth = project_fixture_ctd();
    let mut mutated = truth.clone();
    let first = mutated["bookmarks"]
        .as_array_mut()
        .unwrap()
        .first_mut()
        .unwrap();
    first["node_id"] = Value::from(first["node_id"].as_i64().unwrap() + 1);
    let differences = diff_one(&truth, &mutated);
    assert!(
        differences.iter().any(|d| d.pointer.contains("bookmarks")),
        "bookmark tamper must be detected: {differences:?}"
    );
}

#[test]
fn h02_n5_shared_clone_master_id_tamper_detected() {
    let path = crate::resolve_fixture("test_папка");
    let loaded = ct_storage::multifile::load_multifile(&path).expect("multifile loads");
    let truth = project_document(&loaded.document, "multifile", false);
    let mut mutated = truth.clone();
    let Some(master_row) = mutated["children"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|row| row["master_id"].as_i64().unwrap() > 0)
    else {
        return;
    };
    master_row["master_id"] = Value::from(master_row["master_id"].as_i64().unwrap() + 1);
    let differences = diff_one(&truth, &mutated);
    assert!(
        differences.iter().any(|d| d.pointer.contains("master_id")),
        "shared clone master_id tamper must be detected: {differences:?}"
    );
}

#[test]
fn h02_n6_ctd_text_tamper_detected() {
    let truth = project_fixture_ctd();
    let mut mutated = truth.clone();
    let first_node = mutated["nodes"]
        .as_array_mut()
        .unwrap()
        .first_mut()
        .unwrap();
    first_node["name"] = Value::String("TAMPERED".to_owned());
    let differences = diff_one(&truth, &mutated);
    assert!(
        differences.iter().any(|d| d.pointer.contains("/name")),
        "ctd node tamper must be detected: {differences:?}"
    );
}

#[test]
fn h02_n7_crypt_wrong_password_and_bad_bytes_rejected() {
    let path = crate::resolve_fixture("test_документ.ctx");
    let loaded = load_encrypted(&path, PROBE_PASSWORD).expect("fixture decrypts");
    assert!(!loaded.document.tree.is_empty());

    let wrong = load_encrypted(&path, "wrong-password");
    assert!(
        wrong.is_err(),
        "wrong password must fail the crypt read contract"
    );

    let tmp = std::env::temp_dir().join("ct-t24-bad.ctx");
    std::fs::write(&tmp, b"not a sevenz archive").expect("write bad bytes");
    let bad = load_encrypted(&tmp, PROBE_PASSWORD);
    assert!(
        bad.is_err(),
        "bad encrypted bytes must fail the read contract"
    );
    let _ = std::fs::remove_file(&tmp);
}

#[test]
fn h02_encrypted_roundtrip_preserves_tree() {
    let path = crate::resolve_fixture("test_документ.ctz");
    let source = load_encrypted(&path, PROBE_PASSWORD).expect("load ctz");
    let tmp_dir = std::env::temp_dir().join("ct-t24-h02-ctz");
    let _ = std::fs::remove_dir_all(&tmp_dir);
    std::fs::create_dir_all(&tmp_dir).expect("temp dir");
    let tmp = tmp_dir.join("roundtrip.ctz");
    save_encrypted(&tmp, &source.document, PROBE_PASSWORD).expect("save ctz");
    let back = load_encrypted(&tmp, PROBE_PASSWORD).expect("reload ctz");
    assert_eq!(
        back.document.tree.preorder(),
        source.document.tree.preorder()
    );
    let _ = std::fs::remove_dir_all(&tmp_dir);
}

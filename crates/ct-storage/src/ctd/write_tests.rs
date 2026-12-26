//! Unit tests for the T2.2 `.ctd` writer (all `ctd_write_*`).
//!
//! Covers fixture roundtrip semantic equality, synthetic documents, offset
//! inverse-transform vectors, XML structure, escaping and negative validation.

use std::fs;
use std::path::PathBuf;

use ct_core::{
    AnchorExpandedState, AnchoredObject, Block, Bookmark, CodeBox, Document, EmbeddedFile,
    ImageAnchor, ImageLatex, ImagePng, Justification, NodeContent, NodeData, NodeEntry, NodeId,
    PLAIN_TEXT_SYNTAX, RICH_TEXT_SYNTAX, SpanStyle, Table, TextSpan,
};

use super::read::{load_ctd, parse_ctd_str};
use super::{CtdWriteError, render_ctd, save_ctd};
use base64::Engine as _;

fn fixture_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../ct-testkit/fixtures")
        .join(name)
}

fn plain_data(name: impl Into<String>) -> NodeData {
    NodeData::new(name)
}

fn plain_content(text: impl Into<String>) -> NodeContent {
    NodeContent::from_plain_text(text)
}

fn insert(doc: &mut Document, parent: NodeId, id: i64, entry: NodeEntry) {
    let index = doc.tree.children_of(parent).unwrap().len();
    doc.tree
        .insert_child(parent, index, NodeId::new(id), entry)
        .unwrap();
}

fn plain_entry(name: impl Into<String>, text: impl Into<String>) -> NodeEntry {
    NodeEntry::new(plain_data(name.into()), plain_content(text))
}

// ---------------------------------------------------------------------------
// Semantic roundtrip comparison (read-side normalization: block merge, shared
// master clone, storage_kind tagging; Table raw snippet is rebuilt).
// ---------------------------------------------------------------------------

fn norm_syntax(syntax: &str) -> &str {
    if syntax.is_empty() {
        RICH_TEXT_SYNTAX
    } else {
        syntax
    }
}

fn assert_data_equal(a: &NodeData, b: &NodeData, node_id: i64) {
    assert_eq!(b.name, a.name, "node {node_id} name");
    assert_eq!(
        norm_syntax(&b.syntax),
        norm_syntax(&a.syntax),
        "node {node_id} syntax"
    );
    assert_eq!(b.tags, a.tags, "node {node_id} tags");
    assert_eq!(b.is_readonly, a.is_readonly, "node {node_id} readonly");
    assert_eq!(
        b.exclude_me_from_search, a.exclude_me_from_search,
        "node {node_id} exclude_me"
    );
    assert_eq!(
        b.exclude_children_from_search, a.exclude_children_from_search,
        "node {node_id} exclude_ch"
    );
    assert_eq!(b.custom_icon_id, a.custom_icon_id, "node {node_id} icon");
    assert_eq!(b.is_bold, a.is_bold, "node {node_id} bold");
    assert_eq!(b.is_italic, a.is_italic, "node {node_id} italic");
    assert_eq!(b.is_underline, a.is_underline, "node {node_id} underline");
    assert_eq!(
        b.is_strikethrough, a.is_strikethrough,
        "node {node_id} strike"
    );
    assert_eq!(
        b.foreground_rgb24, a.foreground_rgb24,
        "node {node_id} foreground"
    );
    assert_eq!(b.ts_creation, a.ts_creation, "node {node_id} creation");
    assert_eq!(b.ts_last_save, a.ts_last_save, "node {node_id} lastsave");
}

fn assert_anchor_equal(a: &AnchoredObject, b: &AnchoredObject, node_id: i64) {
    assert_eq!(
        b.char_offset(),
        a.char_offset(),
        "node {node_id} anchor offset"
    );
    assert_eq!(
        b.justification(),
        a.justification(),
        "node {node_id} anchor justification"
    );
    match (a, b) {
        (AnchoredObject::CodeBox(x), AnchoredObject::CodeBox(y)) => {
            assert_eq!(y.text, x.text);
            assert_eq!(norm_syntax(&y.syntax), norm_syntax(&x.syntax));
            assert_eq!(y.width, x.width);
            assert_eq!(y.height, x.height);
            assert_eq!(y.width_in_pixels, x.width_in_pixels);
            assert_eq!(y.highlight_brackets, x.highlight_brackets);
            assert_eq!(y.show_line_numbers, x.show_line_numbers);
        }
        (AnchoredObject::TableHeavy(x), AnchoredObject::TableHeavy(y))
        | (AnchoredObject::TableLight(x), AnchoredObject::TableLight(y)) => {
            assert_eq!(y.col_min, x.col_min);
            assert_eq!(y.col_max, x.col_max);
        }
        (AnchoredObject::ImagePng(x), AnchoredObject::ImagePng(y)) => {
            assert_eq!(y.png, x.png);
            assert_eq!(y.link, x.link);
        }
        (AnchoredObject::ImageAnchor(x), AnchoredObject::ImageAnchor(y)) => {
            assert_eq!(y.anchor_name, x.anchor_name);
            assert_eq!(y.state, x.state);
        }
        (AnchoredObject::ImageLatex(x), AnchoredObject::ImageLatex(y)) => {
            assert_eq!(y.latex, x.latex);
        }
        (AnchoredObject::ImageEmbFile(x), AnchoredObject::ImageEmbFile(y)) => {
            assert_eq!(y.file_name, x.file_name);
            assert_eq!(y.blob, x.blob);
            assert_eq!(y.time, x.time);
        }
        other => panic!("anchor kind mismatch for node {node_id}: {other:?}"),
    }
}

fn assert_content_equal(a: &NodeContent, b: &NodeContent, node_id: i64) {
    assert_eq!(b.plain_text(), a.plain_text(), "node {node_id} plain text");
    assert_eq!(
        b.anchors.len(),
        a.anchors.len(),
        "node {node_id} anchor count"
    );
    for (x, y) in a.anchors.iter().zip(b.anchors.iter()) {
        assert_anchor_equal(x, y, node_id);
    }
}

fn assert_semantic_roundtrip(original: &Document, reloaded: &Document) {
    assert_eq!(original.bookmarks.len(), reloaded.bookmarks.len());
    for (a, b) in original.bookmarks.iter().zip(reloaded.bookmarks.iter()) {
        assert_eq!(a.node_id, b.node_id);
        assert_eq!(a.sequence, b.sequence);
    }
    for id in original.tree.node_ids() {
        let a = original.tree.get(id).unwrap();
        let b = reloaded
            .tree
            .get(id)
            .unwrap_or_else(|| panic!("node {id} missing after roundtrip"));
        assert_eq!(b.shared_master_id, a.shared_master_id);
        assert_eq!(
            reloaded.tree.children_of(id).unwrap(),
            original.tree.children_of(id).unwrap(),
            "node {id} children order"
        );
        if a.shared_master_id.is_some() {
            continue;
        }
        assert_data_equal(&a.data, &b.data, id.raw());
        assert_content_equal(&a.content, &b.content, id.raw());
    }
}

fn rich_entry(name: &str, blocks: Vec<Block>) -> NodeEntry {
    NodeEntry::new(
        NodeData {
            name: name.to_owned(),
            syntax: RICH_TEXT_SYNTAX.to_owned(),
            ..NodeData::default()
        },
        NodeContent::from_parts(blocks, Vec::new()),
    )
}

fn table_snippet() -> String {
    "<table col_min=\"60\" col_max=\"60\" col_widths=\"105,75\"><row><cell>a</cell><cell>b</cell></row></table>".to_owned()
}

/// Extract every `char_offset="N"` in document order.
fn offsets_in(xml: &str) -> Vec<usize> {
    xml.split("char_offset=\"")
        .skip(1)
        .map(|part| {
            let end = part.find('"').expect("offset terminator");
            part[..end].parse().expect("offset number")
        })
        .collect()
}

// ---------------------------------------------------------------------------
// 1. Fixture roundtrip: load -> save -> load, semantic equality.
// ---------------------------------------------------------------------------

#[test]
fn ctd_write_fixture_roundtrip_is_semantically_equal() {
    for fixture in [
        "test_документ.ctd",
        "test_pdf_unicode_link.ctd",
        "MULTI_NODE_TEST_FIXTURE.ctd",
    ] {
        let loaded = load_ctd(fixture_path(fixture)).expect("fixture loads");
        let dir = tempfile::tempdir().expect("temp dir");
        let out_path = dir.path().join("roundtrip.ctd");
        save_ctd(&out_path, &loaded.document).expect("save succeeds");
        let reloaded = load_ctd(&out_path).expect("roundtrip loads");
        assert_eq!(
            loaded.document, reloaded.document,
            "roundtrip diverged for {fixture}"
        );
    }
}

// ---------------------------------------------------------------------------
// 2. Synthetic document: hierarchy, styles, links, four anchor kinds, shared.
// ---------------------------------------------------------------------------

fn synthetic_document() -> Document {
    let mut doc = Document::new();

    // Root-level node 1 with rich text, styled spans and a web link.
    let link_style = SpanStyle {
        link: Some("webs http://example.com".to_owned()),
        ..Default::default()
    };
    let bold_style = SpanStyle {
        weight: Some(ct_core::Weight::Heavy),
        ..Default::default()
    };
    let top = rich_entry(
        "Root",
        vec![
            Block::new(
                Some(Justification::Center),
                vec![
                    TextSpan::new("bold ", bold_style),
                    TextSpan::new("link", link_style),
                ],
            ),
            Block::new(None, vec![TextSpan::plain("plain tail\n")]),
        ],
    );
    insert(&mut doc, NodeId::ROOT, 1, top);

    // Node 2: plain text node with anchors of every persisted kind.
    let codebox = AnchoredObject::CodeBox(CodeBox {
        char_offset: 0,
        justification: Justification::Left,
        text: "println!(\"hi\");".to_owned(),
        syntax: "rust".to_owned(),
        width: 297,
        height: 50,
        width_in_pixels: true,
        highlight_brackets: false,
        show_line_numbers: true,
    });
    let table = AnchoredObject::TableHeavy(Table {
        char_offset: 1,
        justification: Justification::Center,
        text: table_snippet(),
        col_min: 60,
        col_max: 105,
    });
    let light_table = AnchoredObject::TableLight(Table {
        char_offset: 1,
        justification: Justification::Fill,
        text: table_snippet(),
        col_min: 60,
        col_max: 105,
    });
    let png = AnchoredObject::ImagePng(ImagePng {
        char_offset: 2,
        justification: Justification::Left,
        png: vec![0x89, 0x50, 0x4E, 0x47, 0x0A],
        link: "webs http://ansa.it".to_owned(),
    });
    let header = AnchoredObject::ImageAnchor(ImageAnchor {
        char_offset: 2,
        justification: Justification::Left,
        anchor_name: "h1-1".to_owned(),
        state: AnchorExpandedState::Collapsed,
    });
    let latex = AnchoredObject::ImageLatex(ImageLatex {
        char_offset: 3,
        justification: Justification::Left,
        latex: "$a^2+b^2=c^2$".to_owned(),
    });
    let emb = AnchoredObject::ImageEmbFile(EmbeddedFile {
        char_offset: 4,
        justification: Justification::Left,
        file_name: "файл.txt".to_owned(),
        blob: b"hello".to_vec(),
        time: 1_565_442_560,
    });
    let content = NodeContent::from_parts(
        vec![Block::new(
            None,
            vec![TextSpan::plain("anchored widget text body")],
        )],
        vec![codebox, table, light_table, png, header, latex, emb],
    );
    let mut node2 = NodeEntry::new(plain_data("Anchors"), content);
    node2.data.syntax = PLAIN_TEXT_SYNTAX.to_owned();
    insert(&mut doc, NodeId::new(1), 2, node2);

    // Shared node 3 clones master 1; it carries its own child node 4.
    let shared = NodeEntry {
        data: NodeData::default(),
        content: NodeContent::default(),
        shared_master_id: Some(NodeId::new(1)),
    };
    insert(&mut doc, NodeId::ROOT, 3, shared);
    insert(
        &mut doc,
        NodeId::new(3),
        4,
        plain_entry("shared child", "child text"),
    );

    doc.bookmarks.push(Bookmark::new(NodeId::new(1), 1));
    doc.bookmarks.push(Bookmark::new(NodeId::new(2), 2));
    doc
}

#[test]
fn ctd_write_synthetic_document_roundtrips() {
    let doc = synthetic_document();
    let xml = render_ctd(&doc).expect("synthetic renders");
    let reloaded = parse_ctd_str(&xml).expect("written XML parses").document;
    assert_semantic_roundtrip(&doc, &reloaded);
}

#[test]
fn ctd_write_empty_document() {
    let doc = Document::new();
    let xml = render_ctd(&doc).expect("empty renders");
    assert!(xml.starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n"));
    assert!(xml.contains("<bookmarks list=\"\"/>"));
    assert!(xml.contains("<cherrytree>"));
    assert!(xml.contains("</cherrytree>"));
    assert!(!xml.contains("<node"));

    let dir = tempfile::tempdir().expect("temp dir");
    let out = dir.path().join("empty.ctd");
    save_ctd(&out, &doc).expect("empty save");
    let reloaded = load_ctd(&out).expect("empty reload");
    assert_semantic_roundtrip(&doc, &reloaded.document);
}

// ---------------------------------------------------------------------------
// 3. Offset inverse-transform vectors (ctd-schema.md §4.4.1).
// ---------------------------------------------------------------------------

fn vector_document(normalized: &[usize], kinds: &[AnchoredObject]) -> Document {
    let text = "x".repeat(120);
    let mut doc = Document::new();
    let anchors = kinds.to_vec();
    let content =
        NodeContent::from_parts(vec![Block::new(None, vec![TextSpan::plain(text)])], anchors);
    insert(
        &mut doc,
        NodeId::ROOT,
        1,
        NodeEntry::new(plain_data("v"), content),
    );
    // Ensure offsets match the requested normalized values.
    for (anchor, &offset) in doc
        .node(NodeId::new(1))
        .unwrap()
        .content
        .anchors
        .iter()
        .zip(normalized.iter())
    {
        assert_eq!(anchor.char_offset(), offset);
    }
    doc
}

fn codebox_at(offset: usize) -> AnchoredObject {
    AnchoredObject::CodeBox(CodeBox {
        char_offset: offset,
        justification: Justification::Left,
        text: "box".to_owned(),
        syntax: "python".to_owned(),
        width: 297,
        height: 50,
        width_in_pixels: true,
        highlight_brackets: true,
        show_line_numbers: false,
    })
}

fn table_at(offset: usize) -> AnchoredObject {
    AnchoredObject::TableHeavy(Table {
        char_offset: offset,
        justification: Justification::Left,
        text: table_snippet(),
        col_min: 60,
        col_max: 60,
    })
}

fn png_at(offset: usize) -> AnchoredObject {
    AnchoredObject::ImagePng(ImagePng {
        char_offset: offset,
        justification: Justification::Left,
        png: vec![1, 2, 3],
        link: String::new(),
    })
}

#[test]
fn ctd_write_offset_vector_node5() {
    let normalized = [28, 38, 47, 48, 57, 74, 92];
    let kinds = vec![
        codebox_at(28),
        AnchoredObject::ImageAnchor(ImageAnchor {
            char_offset: 38,
            justification: Justification::Left,
            anchor_name: "hdr".to_owned(),
            state: AnchorExpandedState::None,
        }),
        table_at(47),
        AnchoredObject::TableLight(Table {
            char_offset: 48,
            justification: Justification::Left,
            text: table_snippet(),
            col_min: 60,
            col_max: 60,
        }),
        png_at(57),
        AnchoredObject::ImageEmbFile(EmbeddedFile {
            char_offset: 74,
            justification: Justification::Left,
            file_name: "f.txt".to_owned(),
            blob: b"x".to_vec(),
            time: 1,
        }),
        AnchoredObject::ImageLatex(ImageLatex {
            char_offset: 92,
            justification: Justification::Left,
            latex: "x^2".to_owned(),
        }),
    ];
    let doc = vector_document(&normalized, &kinds);
    let xml = render_ctd(&doc).expect("vector renders");
    assert_eq!(
        offsets_in(&xml),
        vec![28, 39, 49, 51, 61, 79, 98],
        "raw = normalized + k"
    );
}

#[test]
fn ctd_write_offset_vector_multi_node() {
    let normalized = [18, 27, 36];
    let kinds = vec![codebox_at(18), table_at(27), png_at(36)];
    let doc = vector_document(&normalized, &kinds);
    let xml = render_ctd(&doc).expect("vector renders");
    assert_eq!(offsets_in(&xml), vec![18, 28, 38]);
}

// ---------------------------------------------------------------------------
// 4. XML structure, escaping, base64, no transient residue.
// ---------------------------------------------------------------------------

#[test]
fn ctd_write_escapes_text_and_attributes() {
    let mut doc = Document::new();
    let mut span = TextSpan::plain("a < b & \"c\" \u{2014}");
    span.style.link = Some("node 1 & \"x\"".to_owned());
    let content = NodeContent::from_parts(
        vec![Block::new(None, vec![span])],
        vec![AnchoredObject::CodeBox(CodeBox {
            char_offset: 0,
            justification: Justification::Left,
            text: "x > y & z".to_owned(),
            syntax: String::new(),
            width: 100,
            height: 100,
            width_in_pixels: false,
            highlight_brackets: false,
            show_line_numbers: false,
        })],
    );
    let mut data = plain_data("name with \"quote\" & <tag>");
    data.tags = "tag\twith\nnewline".to_owned();
    insert(&mut doc, NodeId::ROOT, 1, NodeEntry::new(data, content));

    let xml = render_ctd(&doc).expect("escaping renders");
    assert!(xml.contains("name=\"name with &quot;quote&quot; &amp; &lt;tag&gt;\""));
    assert!(xml.contains("tags=\"tag&#9;with&#10;newline\""));
    assert!(xml.contains("a &lt; b &amp; \"c\""));
    assert!(xml.contains("x &gt; y &amp; z"));
    assert!(xml.contains("link=\"node 1 &amp; &quot;x&quot;\""));
}

#[test]
fn ctd_write_base64_is_single_line_and_no_sha256_or_link_residue() {
    let mut doc = Document::new();
    let png = AnchoredObject::ImagePng(ImagePng {
        char_offset: 0,
        justification: Justification::Left,
        png: (0..=255).collect::<Vec<u8>>(),
        link: String::new(),
    });
    let content = NodeContent::from_parts(
        vec![Block::new(None, vec![TextSpan::plain("img")])],
        vec![png],
    );
    insert(&mut doc, NodeId::ROOT, 1, plain_entry("img", String::new()));
    doc.node_mut(NodeId::new(1)).unwrap().content = content;

    let xml = render_ctd(&doc).expect("png renders");
    assert!(!xml.contains("sha256sum"));
    let encoded =
        base64::engine::general_purpose::STANDARD.encode((0..=255u8).collect::<Vec<u8>>());
    assert!(xml.contains(&encoded));
}

#[test]
fn ctd_write_shared_node_has_only_id_and_master_attrs() {
    let mut doc = Document::new();
    insert(
        &mut doc,
        NodeId::ROOT,
        1,
        plain_entry("master", "master text"),
    );
    let shared = NodeEntry {
        data: NodeData::default(),
        content: NodeContent::default(),
        shared_master_id: Some(NodeId::new(1)),
    };
    insert(&mut doc, NodeId::ROOT, 2, shared);

    let xml = render_ctd(&doc).expect("shared renders");
    assert!(xml.contains("<node unique_id=\"2\" master_id=\"1\">"));
    let shared_line = xml
        .lines()
        .find(|line| line.contains("unique_id=\"2\""))
        .expect("shared node tag");
    assert!(!shared_line.contains("name="));
    assert!(!shared_line.contains("tags="));
    let reloaded = parse_ctd_str(&xml).expect("shared reloads").document;
    assert_eq!(
        reloaded.node(NodeId::new(2)).unwrap().shared_master_id,
        Some(NodeId::new(1))
    );
    assert_semantic_roundtrip(&doc, &reloaded);
}

// ---------------------------------------------------------------------------
// 5. Negative validation.
// ---------------------------------------------------------------------------

#[test]
fn ctd_write_rejects_missing_master() {
    let mut doc = Document::new();
    let shared = NodeEntry {
        data: NodeData::default(),
        content: NodeContent::default(),
        shared_master_id: Some(NodeId::new(99)),
    };
    insert(&mut doc, NodeId::ROOT, 1, shared);
    let err = render_ctd(&doc).expect_err("missing master rejected");
    assert!(matches!(
        err,
        CtdWriteError::MissingMaster {
            node_id: 1,
            master_id: 99
        }
    ));
}

#[test]
fn ctd_write_rejects_shared_cycle() {
    let mut doc = Document::new();
    insert(
        &mut doc,
        NodeId::ROOT,
        1,
        NodeEntry {
            data: NodeData::default(),
            content: NodeContent::default(),
            shared_master_id: Some(NodeId::new(2)),
        },
    );
    insert(
        &mut doc,
        NodeId::ROOT,
        2,
        NodeEntry {
            data: NodeData::default(),
            content: NodeContent::default(),
            shared_master_id: Some(NodeId::new(1)),
        },
    );
    let err = render_ctd(&doc).expect_err("cycle rejected");
    assert!(matches!(err, CtdWriteError::SharedMasterCycle(_)));
}

#[test]
fn ctd_write_rejects_anchor_offset_over_text_length() {
    let mut doc = Document::new();
    let anchor = AnchoredObject::CodeBox(CodeBox {
        char_offset: 99,
        justification: Justification::Left,
        text: "box".to_owned(),
        syntax: String::new(),
        width: 100,
        height: 100,
        width_in_pixels: false,
        highlight_brackets: false,
        show_line_numbers: false,
    });
    let content = NodeContent::from_parts(
        vec![Block::new(None, vec![TextSpan::plain("short")])],
        vec![anchor],
    );
    insert(
        &mut doc,
        NodeId::ROOT,
        1,
        NodeEntry::new(plain_data("o"), content),
    );
    let err = render_ctd(&doc).expect_err("offset overflow rejected");
    assert!(matches!(
        err,
        CtdWriteError::InvalidAnchorOffset {
            node_id: 1,
            offset: 99,
            text_len: 5
        }
    ));
}

#[test]
fn ctd_write_rejects_empty_table() {
    let mut doc = Document::new();
    let table = AnchoredObject::TableHeavy(Table {
        char_offset: 0,
        justification: Justification::Left,
        text: "<table/>".to_owned(),
        col_min: 60,
        col_max: 60,
    });
    let content = NodeContent::from_parts(
        vec![Block::new(None, vec![TextSpan::plain("t")])],
        vec![table],
    );
    insert(
        &mut doc,
        NodeId::ROOT,
        1,
        NodeEntry::new(plain_data("t"), content),
    );
    let err = render_ctd(&doc).expect_err("empty table rejected");
    assert!(matches!(
        err,
        CtdWriteError::InvalidTable {
            node_id: 1,
            offset: 0,
            ..
        }
    ));
}

#[test]
fn ctd_write_rejects_transient_link_anchor() {
    let mut doc = Document::new();
    let link = AnchoredObject::Link(ct_core::LinkObject {
        char_offset: 0,
        justification: Justification::Left,
        target: "node 4".to_owned(),
    });
    let content = NodeContent::from_parts(
        vec![Block::new(None, vec![TextSpan::plain("t")])],
        vec![link],
    );
    insert(
        &mut doc,
        NodeId::ROOT,
        1,
        NodeEntry::new(plain_data("t"), content),
    );
    let err = render_ctd(&doc).expect_err("transient link rejected");
    assert!(matches!(err, CtdWriteError::Unsupported(_)));
}

#[test]
fn ctd_write_rejects_illegal_control_character() {
    let mut doc = Document::new();
    let content = NodeContent::from_plain_text("bad \u{0001} text");
    insert(
        &mut doc,
        NodeId::ROOT,
        1,
        NodeEntry::new(plain_data("t"), content),
    );
    let err = render_ctd(&doc).expect_err("control char rejected");
    assert!(matches!(
        err,
        CtdWriteError::InvalidControlChar {
            node_id: 1,
            codepoint: 0x01
        }
    ));
}

#[test]
fn ctd_write_rejects_control_char_in_node_name() {
    let mut doc = Document::new();
    let data = NodeData::new("bad \u{000B} name");
    insert(
        &mut doc,
        NodeId::ROOT,
        1,
        NodeEntry::new(data, NodeContent::from_plain_text("t")),
    );
    let err = render_ctd(&doc).expect_err("name control char rejected");
    assert!(matches!(
        err,
        CtdWriteError::InvalidControlChar {
            node_id: 1,
            codepoint: 0x0B
        }
    ));
}

#[test]
fn ctd_write_rejects_control_char_in_node_tags() {
    let mut doc = Document::new();
    let mut data = plain_data("t");
    data.tags = "bad \u{0001} tag".to_owned();
    insert(
        &mut doc,
        NodeId::ROOT,
        1,
        NodeEntry::new(data, NodeContent::from_plain_text("t")),
    );
    let err = render_ctd(&doc).expect_err("tags control char rejected");
    assert!(matches!(
        err,
        CtdWriteError::InvalidControlChar {
            node_id: 1,
            codepoint: 0x01
        }
    ));
}

#[test]
fn ctd_write_rejects_control_char_in_node_syntax() {
    let mut doc = Document::new();
    let mut data = plain_data("t");
    data.syntax = "bad \u{000B}".to_owned();
    insert(
        &mut doc,
        NodeId::ROOT,
        1,
        NodeEntry::new(data, NodeContent::from_plain_text("t")),
    );
    let err = render_ctd(&doc).expect_err("syntax control char rejected");
    assert!(matches!(
        err,
        CtdWriteError::InvalidControlChar {
            node_id: 1,
            codepoint: 0x0B
        }
    ));
}

#[test]
fn ctd_write_rejects_control_char_in_table_cell() {
    let mut doc = Document::new();
    let snippet =
        "<table col_min=\"60\" col_max=\"60\"><row><cell>bad \u{0001} cell</cell></row></table>"
            .to_owned();
    let table = AnchoredObject::TableHeavy(Table {
        char_offset: 0,
        justification: Justification::Left,
        text: snippet,
        col_min: 60,
        col_max: 60,
    });
    let content = NodeContent::from_parts(
        vec![Block::new(None, vec![TextSpan::plain("t")])],
        vec![table],
    );
    insert(
        &mut doc,
        NodeId::ROOT,
        1,
        NodeEntry::new(plain_data("t"), content),
    );
    let err = render_ctd(&doc).expect_err("table cell control char rejected");
    assert!(matches!(
        err,
        CtdWriteError::InvalidControlChar {
            node_id: 1,
            codepoint: 0x01
        }
    ));
}

#[test]
fn ctd_write_allows_tab_cr_lf_and_multibyte_in_text_and_attributes() {
    let mut doc = Document::new();
    let mut data = plain_data("中文 α β \t \n \r");
    data.tags = "tag\t中文".to_owned();
    data.syntax = RICH_TEXT_SYNTAX.to_owned();
    let table = AnchoredObject::TableLight(Table {
        char_offset: 0,
        justification: Justification::Left,
        text: "<table col_min=\"60\" col_max=\"60\"><row><cell>中文 \t 单元格\n换行</cell></row></table>".to_owned(),
        col_min: 60,
        col_max: 60,
    });
    let content = NodeContent::from_parts(
        vec![Block::new(None, vec![TextSpan::plain("正文 文本")])],
        vec![table],
    );
    insert(&mut doc, NodeId::ROOT, 1, NodeEntry::new(data, content));
    let xml = render_ctd(&doc).expect("allowed chars render");
    assert!(xml.contains("中文"));
    assert!(xml.contains("&#9;"));
    assert!(xml.contains("&#10;"));
    assert!(xml.contains("&#13;"));
    let reloaded = parse_ctd_str(&xml).expect("parses").document;
    assert_semantic_roundtrip(&doc, &reloaded);
}

#[test]
fn ctd_write_rejects_control_char_in_span_foreground() {
    let mut doc = Document::new();
    let mut style = SpanStyle::plain();
    style.foreground = Some("bad \u{0001}".to_owned());
    let content = NodeContent::from_parts(
        vec![Block::new(None, vec![TextSpan::new("t", style)])],
        Vec::new(),
    );
    insert(
        &mut doc,
        NodeId::ROOT,
        1,
        NodeEntry::new(plain_data("t"), content),
    );
    let err = render_ctd(&doc).expect_err("foreground control char rejected");
    assert!(matches!(
        err,
        CtdWriteError::InvalidControlChar {
            node_id: 1,
            codepoint: 0x01
        }
    ));
}

#[test]
fn ctd_write_rejects_control_char_in_span_background() {
    let mut doc = Document::new();
    let mut style = SpanStyle::plain();
    style.background = Some("bad \u{000B}".to_owned());
    let content = NodeContent::from_parts(
        vec![Block::new(None, vec![TextSpan::new("t", style)])],
        Vec::new(),
    );
    insert(
        &mut doc,
        NodeId::ROOT,
        1,
        NodeEntry::new(plain_data("t"), content),
    );
    let err = render_ctd(&doc).expect_err("background control char rejected");
    assert!(matches!(
        err,
        CtdWriteError::InvalidControlChar {
            node_id: 1,
            codepoint: 0x0B
        }
    ));
}

#[test]
fn ctd_write_allows_valid_span_color_tokens() {
    let mut doc = Document::new();
    let mut foreground = SpanStyle::plain();
    foreground.foreground = Some("#ffff00000000".to_owned());
    let mut background = SpanStyle::plain();
    background.background = Some("#e6e6e6e6fafa".to_owned());
    let content = NodeContent::from_parts(
        vec![Block::new(
            None,
            vec![
                TextSpan::new("亮 ", foreground),
                TextSpan::new("暗", background),
            ],
        )],
        Vec::new(),
    );
    let mut data = plain_data("t");
    data.syntax = RICH_TEXT_SYNTAX.to_owned();
    insert(&mut doc, NodeId::ROOT, 1, NodeEntry::new(data, content));
    let xml = render_ctd(&doc).expect("valid colors render");
    assert!(xml.contains("foreground=\"#ffff00000000\""));
    assert!(xml.contains("background=\"#e6e6e6e6fafa\""));
    let reloaded = parse_ctd_str(&xml).expect("parses").document;
    assert_semantic_roundtrip(&doc, &reloaded);
}

// ---------------------------------------------------------------------------
// 6. Atomic save: invalid path leaves any existing file untouched.
// ---------------------------------------------------------------------------

#[test]
fn ctd_save_rejects_missing_parent_directory() {
    let doc = Document::new();
    let err = save_ctd("/tmp/ct-t22-missing-dir-xyz/roundtrip.ctd", &doc).expect_err("bad path");
    assert!(matches!(err, CtdWriteError::InvalidPath { .. }));
}

#[test]
fn ctd_save_rejects_parent_that_is_a_file_and_keeps_it() {
    let dir = tempfile::tempdir().expect("temp dir");
    let file = dir.path().join("a_file");
    fs::write(&file, "original bytes").expect("seed file");
    let err = save_ctd(file.join("child.ctd"), &Document::new()).expect_err("file parent rejected");
    assert!(matches!(err, CtdWriteError::InvalidPath { .. }));
    assert_eq!(
        fs::read_to_string(&file).expect("file intact"),
        "original bytes"
    );
}

#[test]
fn ctd_save_atomic_success_leaves_byte_level_roundtrip() {
    let doc = synthetic_document();
    let dir = tempfile::tempdir().expect("temp dir");
    let out = dir.path().join("atomically_saved.ctd");
    save_ctd(&out, &doc).expect("atomic save");
    let bytes = fs::read(&out).expect("saved bytes");
    assert!(!bytes.starts_with(&[0xEF, 0xBB, 0xBF]));
    let reloaded = load_ctd(&out).expect("reload");
    assert_semantic_roundtrip(&doc, &reloaded.document);
}

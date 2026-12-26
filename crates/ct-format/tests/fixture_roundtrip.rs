//! Fixture round-trip: per-node plain-text character match and IR/XML
//! stability, using an independent quick-xml walker that does not call the
//! implementation under test for extraction.

#![forbid(unsafe_code)]

use std::fs;
use std::path::PathBuf;

use quick_xml::XmlVersion;
use quick_xml::events::{BytesStart, Event};
use quick_xml::reader::Reader;

use ct_format::{LinkTarget, parse_node_markup, render_node_markup};

/// Element names whose subtree is ignored by the independent walker.
const SKIP_NAMES: &[&str] = &[
    "codebox",
    "table",
    "encoded_png",
    "row",
    "cell",
    "grid",
    "image",
    "node",
];

fn fixture_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("ct-testkit")
        .join("fixtures")
        .join(name)
}

/// Extract every `<node>…</node>` subtree slice from a fixture document,
/// including nested nodes, in document order.
fn extract_node_subtrees(source: &str) -> Vec<String> {
    let mut reader = Reader::from_str(source);
    reader.config_mut().trim_text(false);
    let mut stack: Vec<(String, usize)> = Vec::new();
    let mut subtrees: Vec<String> = Vec::new();

    loop {
        let before = reader.buffer_position() as usize;
        let event = reader.read_event().expect("fixture XML is well formed");
        match event {
            Event::Start(start) => {
                let name = start.name().into_inner().to_owned();
                stack.push((name, before));
            }
            Event::Empty(start) => {
                let name = start.name().into_inner().to_owned();
                // Self-closing elements never pushed a frame; record the node
                // slice but leave the stack untouched.
                if name == "node" {
                    let after = reader.buffer_position() as usize;
                    subtrees.push(source[before..after].to_owned());
                }
            }
            Event::End(end) => {
                let name = end.name().into_inner().to_owned();
                let popped = stack.pop().expect("balanced node nesting");
                if name == "node" {
                    let after = reader.buffer_position() as usize;
                    subtrees.push(source[popped.1..after].to_owned());
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    subtrees
}

/// Independent slot text stream: concatenate `<rich_text>` text in document
/// order, skipping non-text subtrees and nested nodes.
fn slot_text_stream(xml: &str) -> String {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(false);
    let mut skip_depth: u32 = 0;
    let mut in_rich_text = false;
    let mut root_wrapper_seen = false;
    let mut out = String::new();

    loop {
        let event = reader.read_event().expect("fixture XML is well formed");
        match event {
            Event::Start(start) => {
                let name = start.name().into_inner().to_owned();
                if name == "rich_text" && skip_depth == 0 {
                    in_rich_text = true;
                } else if skip_depth == 0 && name == "node" && !root_wrapper_seen {
                    root_wrapper_seen = true;
                } else if skip_depth == 0 && !SKIP_NAMES.contains(&name.as_str()) {
                    // Wrapper element: descendants stay collectable.
                } else {
                    skip_depth += 1;
                }
            }
            Event::End(end) => {
                let name = end.name().into_inner().to_owned();
                if name == "rich_text" && in_rich_text {
                    in_rich_text = false;
                } else {
                    skip_depth = skip_depth.saturating_sub(1);
                }
            }
            Event::Text(text) if in_rich_text => {
                out.push_str(text.xml10_content().as_ref());
            }
            Event::CData(data) if in_rich_text => {
                out.push_str(data.xml10_content().as_ref());
            }
            Event::GeneralRef(reference) if in_rich_text => {
                let resolved = reference
                    .resolve_char_ref()
                    .expect("valid character reference");
                match resolved {
                    Some(ch) => out.push(ch),
                    None => {
                        let ch = match reference.as_ref() {
                            "lt" => '<',
                            "gt" => '>',
                            "amp" => '&',
                            "quot" => '"',
                            "apos" => '\'',
                            other => panic!("unsupported entity: {other}"),
                        };
                        out.push(ch);
                    }
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    out
}

/// Collect every `link` attribute value from a subtree, in document order.
///
/// The set spans the whole node subtree, including anchored elements such as
/// `encoded_png`: in `test_документ.ctd` the sixth `webs` link comes from an
/// `encoded_png` anchor rather than a `<rich_text>` slot. This is intentional,
/// not a parsing bug.
fn link_values(xml: &str) -> Vec<String> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(false);
    let mut links = Vec::new();

    loop {
        let event = reader.read_event().expect("fixture XML is well formed");
        match event {
            Event::Start(start) => {
                collect_link_attr(&start, &mut links);
            }
            Event::Eof => break,
            _ => {}
        }
    }
    links
}

fn collect_link_attr(start: &BytesStart<'_>, links: &mut Vec<String>) {
    for attribute in start.attributes() {
        let attribute = attribute.expect("valid attribute");
        let name = attribute.key.into_inner().to_owned();
        if name == "link" {
            let value = attribute
                .normalized_value(XmlVersion::Implicit1_0)
                .expect("valid attribute value")
                .into_owned();
            if !value.is_empty() {
                links.push(value);
            }
        }
    }
}

fn check_fixture_roundtrip(name: &str) -> Vec<String> {
    let source = fs::read_to_string(fixture_path(name)).expect("fixture readable");
    let subtrees = extract_node_subtrees(&source);
    assert!(!subtrees.is_empty(), "fixture yielded no nodes: {name}");
    let mut all_links = Vec::new();

    for subtree in &subtrees {
        let expected_text = slot_text_stream(subtree);
        let content = parse_node_markup(subtree).expect("node markup parses");
        assert_eq!(
            content.plain_text(),
            expected_text,
            "plain text mismatch for a node in {name}"
        );

        let rendered = render_node_markup(&content);
        let reparsed = parse_node_markup(&rendered).expect("rendered markup parses");
        assert_eq!(
            reparsed, content,
            "IR round trip failed for a node in {name}"
        );
        assert_eq!(
            render_node_markup(&reparsed),
            rendered,
            "XML re-render unstable for a node in {name}"
        );

        all_links.extend(link_values(subtree));
    }
    all_links
}

#[test]
fn test_document_fixture_plain_text_and_roundtrip() {
    let links = check_fixture_roundtrip("test_документ.ctd");

    let parsed: Vec<LinkTarget> = links
        .iter()
        .map(String::as_str)
        .map(LinkTarget::parse)
        .collect();
    assert_eq!(
        parsed,
        vec![
            LinkTarget::Webs {
                url: "http://www.ansa.it".to_owned()
            },
            LinkTarget::Node {
                node_id: 4,
                anchor: None,
            },
            LinkTarget::Node {
                node_id: 5,
                anchor: Some("йцукенгшщз".to_owned()),
            },
            LinkTarget::Fold {
                path: b"/etc".to_vec()
            },
            LinkTarget::File {
                path: b"/etc/fstab".to_vec()
            },
            LinkTarget::Webs {
                url: "http://www.ansa.it".to_owned()
            },
        ]
    );
}

#[test]
fn pdf_unicode_link_fixture_classification() {
    let links = check_fixture_roundtrip("test_pdf_unicode_link.ctd");
    let parsed: Vec<LinkTarget> = links
        .iter()
        .map(String::as_str)
        .map(LinkTarget::parse)
        .collect();
    assert_eq!(
        parsed,
        vec![
            LinkTarget::File {
                path: "D:\\foo\\bar (résumé).txt".as_bytes().to_vec()
            },
            LinkTarget::File {
                path: "C:\\foo\\bar (résumé).txt".as_bytes().to_vec()
            },
            LinkTarget::File {
                path: "C:\\foo\\a#b&c'd%.txt".as_bytes().to_vec()
            },
            LinkTarget::Fold {
                path: "relative\\résumé.txt".as_bytes().to_vec()
            },
        ]
    );
}

#[test]
fn multi_node_fixture_file_links_decode_to_non_empty_paths() {
    let links = check_fixture_roundtrip("MULTI_NODE_TEST_FIXTURE.ctd");
    let parsed: Vec<LinkTarget> = links
        .iter()
        .map(String::as_str)
        .map(LinkTarget::parse)
        .collect();
    let file_links: Vec<&LinkTarget> = parsed
        .iter()
        .filter(|target| matches!(target, LinkTarget::File { .. }))
        .collect();
    assert_eq!(file_links.len(), 3);
    let paths: Vec<String> = file_links
        .iter()
        .map(|target| match target {
            LinkTarget::File { path } => String::from_utf8_lossy(path).into_owned(),
            other => panic!("expected file link, got {other:?}"),
        })
        .collect();
    assert_eq!(
        paths,
        vec![
            "D:\\foo\\bar (test).txt",
            "D:\\foo\\bar (résumé).txt",
            "C:\\foo\\bar (résumé).txt",
        ]
    );
}

#[test]
fn ctb_node_text_sample_roundtrips() {
    // Mirrors the `node.txt` payload of node 4 in test_документ.ctb.
    let xml = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<node><rich_text>second rich\n</rich_text></node>";
    let content = parse_node_markup(xml).expect("ctb node.txt parses");
    assert_eq!(content.plain_text(), "second rich\n");
    let rendered = render_node_markup(&content);
    assert_eq!(rendered, xml);
    let reparsed = parse_node_markup(&rendered).expect("rendered ctb node.txt parses");
    assert_eq!(reparsed, content);
}

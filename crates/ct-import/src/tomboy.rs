//! Tomboy/Gnote `.note` XML importer (spec §6.4).
//!
//! The note title is the node name; a `system:notebook:<name>` tag groups the note
//! under a parent node. Inline markup: bold, italic, strikethrough, highlight,
//! monospace, size (small/large/huge), web links, internal links and list items.

use std::path::Path;

use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};

use ct_core::{FontFamily, NodeContent, SpanStyle, TextScale, Weight};

use crate::common::{CHARS_LISTBUL, INTERNAL_PREFIX, RawNode, Syntax, read_utf8};
use crate::error::{ImportError, ImportWarning};

#[derive(Debug, Clone, Default)]
struct DomEl {
    name: String,
    text: String,
    children: Vec<DomNode>,
}

#[derive(Debug, Clone)]
enum DomNode {
    El(DomEl),
    Text(String),
}

/// Import a Tomboy note file; returns one node (possibly wrapped in its notebook parent).
pub fn import_tomboy_file(
    path: &Path,
    warnings: &mut Vec<ImportWarning>,
) -> Result<Vec<RawNode>, ImportError> {
    let text = read_utf8(path)?;
    let root = parse_dom(&text, path)?;

    let note = find_note(&root)
        .ok_or_else(|| ImportError::invalid_data(path, "Tomboy note has no <note> element"))?;

    let name = child_text(note, "title").unwrap_or_else(|| "???".to_owned());
    if name.len() > 18 && name.ends_with(" Notebook Template") {
        warnings.push(ImportWarning::new(
            "template_skipped",
            format!("note '{name}' is a template"),
        ));
        return Ok(Vec::new());
    }

    let parent_name = note.children.iter().find_map(|c| match c {
        DomNode::El(el) if el.name == "tags" => el.children.iter().find_map(|t| match t {
            DomNode::El(tag) if tag.name == "tag" => {
                let v = tag.text.clone();
                v.strip_prefix("system:notebook:").map(|p| p.to_owned())
            }
            _ => None,
        }),
        _ => None,
    });

    let content_el = note
        .children
        .iter()
        .find_map(|c| match c {
            DomNode::El(el) if el.name == "text" => el.children.iter().find_map(|t| match t {
                DomNode::El(inner) if inner.name == "note-content" => Some(inner.clone()),
                _ => None,
            }),
            _ => None,
        })
        .ok_or_else(|| {
            ImportError::invalid_data(path, "Tomboy note has no <text><note-content>")
        })?;

    let mut builder = RichBuilderLocal::default();
    walk_el(&content_el, &SpanStyle::default(), &mut builder, warnings);
    let node = RawNode::new(name, Syntax::Rich).with_content(builder.finish());

    Ok(match parent_name {
        Some(parent) if !parent.is_empty() => {
            let mut wrapper = RawNode::new(parent, Syntax::Rich);
            wrapper.children = vec![node];
            vec![wrapper]
        }
        _ => vec![node],
    })
}

fn parse_dom(text: &str, path: &Path) -> Result<DomEl, ImportError> {
    let mut reader = Reader::from_str(text);
    let mut stack: Vec<DomEl> = Vec::new();
    let mut root: Option<DomEl> = None;

    loop {
        match reader.read_event() {
            Ok(Event::Start(start)) => {
                let el = DomEl {
                    name: decode_name(&start),
                    text: String::new(),
                    children: Vec::new(),
                };
                stack.push(el);
            }
            Ok(Event::Empty(start)) => {
                let el = DomEl {
                    name: decode_name(&start),
                    text: String::new(),
                    children: Vec::new(),
                };
                if let Some(top) = stack.last_mut() {
                    top.children.push(DomNode::El(el));
                } else {
                    root = Some(el);
                }
            }
            Ok(Event::Text(t)) => {
                let text = t
                    .xml_content(quick_xml::XmlVersion::Implicit1_0)
                    .into_owned();
                if let Some(top) = stack.last_mut() {
                    top.children.push(DomNode::Text(text));
                }
            }
            Ok(Event::End(_)) => {
                let mut el = stack.pop().ok_or_else(|| {
                    ImportError::invalid_data(path, "unbalanced Tomboy XML end tag")
                })?;
                el.text = el
                    .children
                    .iter()
                    .filter_map(|c| match c {
                        DomNode::Text(t) => Some(t.as_str()),
                        _ => None,
                    })
                    .collect();
                match stack.last_mut() {
                    Some(top) => top.children.push(DomNode::El(el)),
                    None => root = Some(el),
                }
            }
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(e) => return Err(ImportError::invalid_data(path, e.to_string())),
        }
    }
    root.ok_or_else(|| ImportError::invalid_data(path, "empty Tomboy XML"))
}

fn decode_name(start: &BytesStart) -> String {
    start.name().0.to_owned()
}

fn find_note(el: &DomEl) -> Option<&DomEl> {
    if el.name == "note" {
        return Some(el);
    }
    el.children.iter().find_map(|c| match c {
        DomNode::El(child) => find_note(child),
        _ => None,
    })
}

fn child_text(el: &DomEl, name: &str) -> Option<String> {
    el.children.iter().find_map(|c| match c {
        DomNode::El(child) if child.name == name => Some(child.text.clone()),
        _ => None,
    })
}

#[derive(Default)]
struct RichBuilderLocal {
    blocks: Vec<ct_core::Block>,
    anchors: Vec<ct_core::AnchoredObject>,
    spans: Vec<ct_core::TextSpan>,
}

impl RichBuilderLocal {
    fn finish(self) -> NodeContent {
        let blocks = if self.spans.is_empty() {
            self.blocks
        } else {
            let mut blocks = self.blocks;
            blocks.push(ct_core::Block::new(None, self.spans));
            blocks
        };
        NodeContent::from_parts(blocks, self.anchors)
    }
}

fn walk_el(
    el: &DomEl,
    parent: &SpanStyle,
    builder: &mut RichBuilderLocal,
    warnings: &mut Vec<ImportWarning>,
) {
    // Child style inherits the accumulated parent context, then this tag's own
    // attributes are overlaid on top (upstream `_curr_attributes` accumulation).
    let mut style = parent.clone();
    let mut list_item = false;
    let mut internal = false;
    match el.name.as_str() {
        "bold" => style.weight = Some(Weight::Heavy),
        "italic" => style.italic = true,
        "strikethrough" => style.strikethrough = true,
        "highlight" => style.background = Some(crate::common::COLOR_HIGHLIGHT.to_owned()),
        "monospace" => style.family = Some(FontFamily::Monospace),
        "size:small" => style.scale = Some(TextScale::Small),
        "size:large" => style.scale = Some(TextScale::H2),
        "size:huge" => style.scale = Some(TextScale::H1),
        "link:url" => style.link = Some("webs ".to_owned()),
        "list-item" => list_item = true,
        "link:internal" => internal = true,
        _ => {}
    }

    for child in &el.children {
        match child {
            DomNode::El(child_el) => walk_el(child_el, &style, builder, warnings),
            DomNode::Text(text) => {
                let mut text = text.clone();
                if list_item {
                    text = format!("{} {text}", CHARS_LISTBUL[0]);
                }
                let mut span_style = style.clone();
                if let Some(prefix) = span_style.link.as_ref()
                    && prefix == "webs "
                {
                    span_style.link = Some(format!("webs {text}"));
                }
                if internal {
                    span_style.link = Some(format!("{INTERNAL_PREFIX}{text}"));
                }
                if !text.is_empty() {
                    builder.spans.push(ct_core::TextSpan::new(text, span_style));
                }
            }
        }
    }
    let _ = warnings;
}

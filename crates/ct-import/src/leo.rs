//! Leo `.leo` outline importer (spec §6.10).
//!
//! `<tnodes>` carry node bodies keyed by `tx`; `<vnodes>` carry names and the
//! nesting tree. Dangling gnx references are skipped with a warning; the upstream
//! "Leo Root" wrapper node is preserved.

use std::collections::BTreeMap;
use std::path::Path;

use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};

use ct_core::NodeContent;

use crate::common::{RawNode, Syntax, read_utf8};
use crate::error::{ImportError, ImportWarning};

struct LeoModel {
    names: BTreeMap<String, String>,
    contents: BTreeMap<String, String>,
    children: BTreeMap<String, Vec<String>>,
    roots: Vec<String>,
}

/// Import a Leo outline file; the upstream "Leo Root" wrapper is discarded (spec §3.2).
pub fn import_leo_file(
    path: &Path,
    warnings: &mut Vec<ImportWarning>,
) -> Result<Vec<RawNode>, ImportError> {
    let text = read_utf8(path)?;
    let model = parse_leo(&text, path)?;

    let mut roots: Vec<RawNode> = Vec::new();
    let mut root_ids = model.roots.clone();
    root_ids.sort();
    for tx in root_ids {
        if let Some(node) = build_node(&tx, &model, warnings) {
            roots.push(node);
        }
    }
    Ok(roots)
}

fn build_node(tx: &str, model: &LeoModel, warnings: &mut Vec<ImportWarning>) -> Option<RawNode> {
    let name = match model.names.get(tx) {
        Some(name) => name.clone(),
        None => {
            warnings.push(ImportWarning::new(
                "dangling_gnx",
                format!("Leo gnx '{tx}' has no matching vnode"),
            ));
            return None;
        }
    };
    let content = model.contents.get(tx).cloned().unwrap_or_default();
    let mut node =
        RawNode::new(name, Syntax::Plain).with_content(NodeContent::from_plain_text(content));
    if let Some(kids) = model.children.get(tx) {
        let mut kids = kids.clone();
        kids.sort();
        for child_tx in kids {
            if let Some(child) = build_node(&child_tx, model, warnings) {
                node.children.push(child);
            }
        }
    }
    Some(node)
}

fn parse_leo(text: &str, path: &Path) -> Result<LeoModel, ImportError> {
    let mut reader = Reader::from_str(text);
    let mut stack: Vec<XmlEl> = Vec::new();
    let mut root: Option<XmlEl> = None;

    loop {
        match reader.read_event() {
            Ok(Event::Start(start)) => stack.push(XmlEl::new(&start)),
            Ok(Event::Empty(start)) => {
                let el = XmlEl::new(&start);
                if let Some(top) = stack.last_mut() {
                    top.children.push(DomNode::El(el));
                }
            }
            Ok(Event::Text(t)) => {
                let t = t
                    .xml_content(quick_xml::XmlVersion::Implicit1_0)
                    .into_owned();
                if let Some(top) = stack.last_mut() {
                    top.children.push(DomNode::Text(t));
                }
            }
            Ok(Event::End(_)) => {
                let mut el = stack
                    .pop()
                    .ok_or_else(|| ImportError::invalid_data(path, "unbalanced Leo XML end tag"))?;
                let mut text = String::new();
                el.children.retain(|c| match c {
                    DomNode::Text(t) => {
                        text.push_str(t);
                        false
                    }
                    _ => true,
                });
                el.text = text;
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

    let root = root.ok_or_else(|| ImportError::invalid_data(path, "empty Leo XML"))?;
    let vnodes = find_child(&root, "vnodes")
        .ok_or_else(|| ImportError::invalid_data(path, "Leo document has no <vnodes>"))?;
    let tnodes = find_child(&root, "tnodes")
        .ok_or_else(|| ImportError::invalid_data(path, "Leo document has no <tnodes>"))?;

    let mut model = LeoModel {
        names: BTreeMap::new(),
        contents: BTreeMap::new(),
        children: BTreeMap::new(),
        roots: Vec::new(),
    };
    collect_tnodes(tnodes, &mut model);
    collect_vnodes(vnodes, &mut model, true);
    Ok(model)
}

#[derive(Debug)]
enum DomNode {
    El(XmlEl),
    Text(String),
}

#[derive(Debug, Default)]
struct XmlEl {
    name: String,
    attrs: BTreeMap<String, String>,
    text: String,
    children: Vec<DomNode>,
}

impl XmlEl {
    fn new(start: &BytesStart) -> Self {
        let mut attrs = BTreeMap::new();
        for attr in start.attributes().flatten() {
            let key = attr.key.0.to_owned();
            let value = attr
                .normalized_value(quick_xml::XmlVersion::Implicit1_0)
                .map(|v| v.into_owned())
                .unwrap_or_default();
            attrs.insert(key, value);
        }
        Self {
            name: start.name().0.to_owned(),
            attrs,
            text: String::new(),
            children: Vec::new(),
        }
    }
}

fn find_child<'a>(el: &'a XmlEl, name: &str) -> Option<&'a XmlEl> {
    el.children.iter().find_map(|c| match c {
        DomNode::El(child) if child.name == name => Some(child),
        _ => None,
    })
}

fn collect_tnodes(el: &XmlEl, model: &mut LeoModel) {
    if el.name == "t"
        && let Some(tx) = el.attrs.get("tx")
    {
        model.contents.insert(tx.clone(), el.text.trim().to_owned());
    }
    for child in &el.children {
        if let DomNode::El(child_el) = child {
            collect_tnodes(child_el, model);
        }
    }
}

fn collect_vnodes(el: &XmlEl, model: &mut LeoModel, is_root: bool) {
    if el.name == "v" {
        let tx = match el.attrs.get("t") {
            Some(tx) => tx.clone(),
            None => {
                for child in &el.children {
                    if let DomNode::El(child_el) = child {
                        collect_vnodes(child_el, model, false);
                    }
                }
                return;
            }
        };
        let name = find_child(el, "vh")
            .map(|vh| vh.text.trim().to_owned())
            .unwrap_or_default();
        model.names.insert(tx.clone(), name);
        if is_root {
            model.roots.push(tx.clone());
        }
        for child in &el.children {
            if let DomNode::El(child_el) = child {
                if child_el.name != "v" {
                    continue;
                }
                if let Some(child_tx) = child_el.attrs.get("t") {
                    model
                        .children
                        .entry(tx.clone())
                        .or_default()
                        .push(child_tx.clone());
                }
                collect_vnodes(child_el, model, false);
            }
        }
    } else {
        for child in &el.children {
            if let DomNode::El(child_el) = child {
                collect_vnodes(child_el, model, is_root);
            }
        }
    }
}

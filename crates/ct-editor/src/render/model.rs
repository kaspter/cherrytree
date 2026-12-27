//! Pure render model projected from the [`ct_core`] document.
//!
//! This layer deliberately carries no GPUI / gpui-rich types: it only copies
//! the readable facts the presentation layer needs. The conversion to
//! gpui-rich `Document` lives in the sibling [`super::builder`] module, so
//! the projection and the style/table parsers stay testable headless.
//!
//! Spec: `docs/rust/spec/readonly-render.md` §2.

use ct_core::{
    AnchorExpandedState, AnchoredObject, Document, Justification, NodeEntry, NodeId, TextSpan,
};

/// Node-level base style applied to every span unless overridden by the span.
///
/// Only rich-text nodes carry node-level style defaults; plain-text nodes
/// (`syntax == "plain-text"`) project an empty base (spec §3.1).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BaseStyle {
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strikethrough: bool,
    pub foreground: Option<(u8, u8, u8)>,
}

/// One rendered paragraph: justification plus its styled spans.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RenderBlock {
    pub justification: Option<Justification>,
    pub spans: Vec<TextSpan>,
}

/// Read-only projection of a persisted anchored object (spec §4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RenderObject {
    CodeBox {
        char_offset: usize,
        justification: Justification,
        text: String,
        syntax: String,
        show_line_numbers: bool,
        highlight_brackets: bool,
        width: i32,
        height: i32,
        width_in_pixels: bool,
    },
    Table {
        char_offset: usize,
        justification: Justification,
        light: bool,
        text: String,
        col_min: i32,
        col_max: i32,
    },
    ImagePng {
        char_offset: usize,
        justification: Justification,
        png: Vec<u8>,
        link: String,
    },
    ImageAnchor {
        char_offset: usize,
        justification: Justification,
        anchor_name: String,
        state: AnchorExpandedState,
    },
    ImageLatex {
        char_offset: usize,
        justification: Justification,
        latex: String,
    },
    EmbeddedFile {
        char_offset: usize,
        justification: Justification,
        file_name: String,
        blob: Vec<u8>,
        time: i64,
    },
}

impl RenderObject {
    /// Character offset of the object in the concatenated node text stream.
    pub fn char_offset(&self) -> usize {
        match self {
            Self::CodeBox { char_offset, .. }
            | Self::Table { char_offset, .. }
            | Self::ImagePng { char_offset, .. }
            | Self::ImageAnchor { char_offset, .. }
            | Self::ImageLatex { char_offset, .. }
            | Self::EmbeddedFile { char_offset, .. } => *char_offset,
        }
    }

    /// Whether the object renders inline inside the current paragraph.
    ///
    /// PNG and the header anchor are inline atomic objects; code boxes,
    /// tables, LaTeX placeholders and embedded files are block-level.
    pub fn is_inline(&self) -> bool {
        matches!(self, Self::ImagePng { .. } | Self::ImageAnchor { .. })
    }
}

/// Projection of one node, ready for the presentation layer.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RenderNode {
    pub node_id: i64,
    pub name: String,
    pub rich_text: bool,
    pub base: BaseStyle,
    pub blocks: Vec<RenderBlock>,
    pub objects: Vec<RenderObject>,
}

/// Resolve the entry that actually owns the visible content.
///
/// A shared node (`shared_master_id`) inherits its data/content from the
/// master entry; if the master is missing the entry itself is the fallback
/// (spec §2.1, core-model shared-node semantics).
pub fn resolve_node(doc: &Document, id: NodeId) -> Option<&NodeEntry> {
    let entry = doc.node(id)?;
    match entry.shared_master_id {
        Some(master) => doc.node(master).or(Some(entry)),
        None => Some(entry),
    }
}

/// Project a node to the render model. Returns `None` when the node id is
/// absent from the document.
pub fn build_render_node(doc: &Document, id: NodeId) -> Option<RenderNode> {
    let entry = resolve_node(doc, id)?;
    let data = &entry.data;
    let rich_text = data.is_rich_text();

    let base = if rich_text {
        let fg = data.foreground_rgb24.map(|rgb| {
            let v = rgb.value();
            (
                ((v >> 16) & 0xff) as u8,
                ((v >> 8) & 0xff) as u8,
                (v & 0xff) as u8,
            )
        });
        BaseStyle {
            bold: data.is_bold,
            italic: data.is_italic,
            underline: data.is_underline,
            strikethrough: data.is_strikethrough,
            foreground: fg,
        }
    } else {
        BaseStyle::default()
    };

    let blocks = entry
        .content
        .blocks
        .iter()
        .map(|block| RenderBlock {
            justification: block.justification,
            spans: block.spans.clone(),
        })
        .collect();

    let objects = entry
        .content
        .anchors
        .iter()
        .map(project_object)
        .collect::<Option<Vec<_>>>()
        .unwrap_or_default();

    Some(RenderNode {
        node_id: id.raw(),
        name: data.name.clone(),
        rich_text,
        base,
        blocks,
        objects,
    })
}

fn project_object(object: &AnchoredObject) -> Option<RenderObject> {
    match object {
        AnchoredObject::CodeBox(inner) => Some(RenderObject::CodeBox {
            char_offset: inner.char_offset,
            justification: inner.justification,
            text: inner.text.clone(),
            syntax: inner.syntax.clone(),
            show_line_numbers: inner.show_line_numbers,
            highlight_brackets: inner.highlight_brackets,
            width: inner.width,
            height: inner.height,
            width_in_pixels: inner.width_in_pixels,
        }),
        AnchoredObject::TableHeavy(table) | AnchoredObject::TableLight(table) => {
            let light = matches!(object, AnchoredObject::TableLight(_));
            Some(RenderObject::Table {
                char_offset: table.char_offset,
                justification: table.justification,
                light,
                text: table.text.clone(),
                col_min: table.col_min,
                col_max: table.col_max,
            })
        }
        AnchoredObject::ImagePng(inner) => Some(RenderObject::ImagePng {
            char_offset: inner.char_offset,
            justification: inner.justification,
            png: inner.png.clone(),
            link: inner.link.clone(),
        }),
        AnchoredObject::ImageAnchor(inner) => Some(RenderObject::ImageAnchor {
            char_offset: inner.char_offset,
            justification: inner.justification,
            anchor_name: inner.anchor_name.clone(),
            state: inner.state,
        }),
        AnchoredObject::ImageLatex(inner) => Some(RenderObject::ImageLatex {
            char_offset: inner.char_offset,
            justification: inner.justification,
            latex: inner.latex.clone(),
        }),
        AnchoredObject::ImageEmbFile(inner) => Some(RenderObject::EmbeddedFile {
            char_offset: inner.char_offset,
            justification: inner.justification,
            file_name: inner.file_name.clone(),
            blob: inner.blob.clone(),
            time: inner.time,
        }),
        // Transient link view is not a persisted widget; the link itself lives
        // on the span style and is projected there.
        AnchoredObject::Link(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ct_core::{NodeContent, NodeData};

    fn doc_with_node() -> (Document, NodeId) {
        let mut doc = Document::with_storage_kind(ct_core::StorageKind::Ctb);
        let data = NodeData::new("root node");
        let id = doc
            .create_node(NodeId::ROOT, data, NodeContent::default())
            .unwrap();
        (doc, id)
    }

    #[test]
    fn projects_missing_node_as_none() {
        let (doc, _) = doc_with_node();
        assert!(build_render_node(&doc, NodeId::new(999)).is_none());
    }

    #[test]
    fn plain_text_node_has_empty_base() {
        let (doc, id) = doc_with_node();
        let node = build_render_node(&doc, id).unwrap();
        assert!(!node.rich_text);
        assert_eq!(node.base, BaseStyle::default());
    }

    #[test]
    fn shared_node_resolves_to_master() {
        let mut doc = Document::with_storage_kind(ct_core::StorageKind::Ctb);
        let master = doc
            .create_node(
                NodeId::ROOT,
                NodeData::new("master"),
                NodeContent::default(),
            )
            .unwrap();
        let shared = doc
            .create_node(
                NodeId::ROOT,
                NodeData::new("shared"),
                NodeContent::default(),
            )
            .unwrap();
        // Simulate the storage-layer shared linkage.
        doc.node_mut(shared).unwrap().shared_master_id = Some(master);

        let entry = resolve_node(&doc, shared).unwrap();
        assert_eq!(entry.data.name, "master");
    }
}

//! Display-free mutable document session for the main window.
//!
//! T9.5 moves the shell from a read-only `Arc<Document>` snapshot to a live
//! mutable session: the selected node, the dirty flag and the editor cursor
//! position are kept next to the core document, and every tree write flows
//! through [`apply_tree_op`]. This module owns none of the GPUI views; the
//! shell entity projects the session into the tree/editor/find-bar views after
//! each mutation, so the same state machine is testable headless (the ct-ui
//! crate is built without the gpui-kit `test-support` feature).
//!
//! Spec: `docs/rust/spec/m9-tree-edit.md` §4.4.

#![forbid(unsafe_code)]

use ct_core::{Block, Document, NodeContent, NodeId, TextSpan};

use crate::rich_ops::{TextTransform, apply_text_transform};
use crate::statusbar::CursorPos;
use crate::tree::ops::{TreeOp, TreeOpContext, TreeOpError, TreeOpResult, apply_tree_op};

/// Mutable session shared by the shell, the tree sidebar and the editor.
#[derive(Debug, Clone)]
pub struct DocSession {
    doc: Option<Document>,
    selected: Option<NodeId>,
    dirty: bool,
    cursor: Option<CursorPos>,
}

impl Default for DocSession {
    fn default() -> Self {
        Self::new(None)
    }
}

impl DocSession {
    /// Wrap an open document; the first preorder node becomes the selection.
    pub fn new(doc: Option<Document>) -> Self {
        let selected = doc
            .as_ref()
            .and_then(|doc| doc.tree.preorder().first().copied());
        Self {
            doc,
            selected,
            dirty: false,
            cursor: None,
        }
    }

    /// Read-only access to the core document (kept compatible with the
    /// existing `ShellApp::document()` contract).
    pub fn document(&self) -> Option<&Document> {
        self.doc.as_ref()
    }

    /// Mutable access to the core document, if one is open.
    pub fn document_mut(&mut self) -> Option<&mut Document> {
        self.doc.as_mut()
    }

    /// The currently selected node, if any.
    pub fn selected(&self) -> Option<NodeId> {
        self.selected
    }

    /// Whether the session has unsaved modifications.
    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    /// Last editor cursor position (0-based row/col), if the editor holds a
    /// text caret.
    pub fn cursor(&self) -> Option<CursorPos> {
        self.cursor
    }

    /// Whether the selected node allows editing (`!is_readonly`).
    ///
    /// Shared nodes resolve onto their master before the readonly flag is read,
    /// mirroring the rendered content, so the editable gate and the write-back
    /// target stay on the same holder.
    pub fn selected_editable(&self) -> bool {
        let Some(id) = self.selected else {
            return false;
        };
        let Some(doc) = self.doc.as_ref() else {
            return false;
        };
        let holder = resolve_holder(doc, id);
        doc.node(holder)
            .map(|entry| !entry.data.is_readonly)
            .unwrap_or(false)
    }

    /// Replace the open document; previous session state is reset.
    pub fn attach(&mut self, doc: Document) -> Option<NodeId> {
        self.doc = Some(doc);
        self.dirty = false;
        self.cursor = None;
        self.selected = self
            .doc
            .as_ref()
            .and_then(|doc| doc.tree.preorder().first().copied());
        self.selected
    }

    /// Release the current document and reset all session state.
    pub fn release(&mut self) {
        self.doc = None;
        self.selected = None;
        self.dirty = false;
        self.cursor = None;
    }

    /// Select a node that must exist in the current document.
    pub fn select(&mut self, id: Option<NodeId>) {
        let valid = id
            .and_then(|id| self.doc.as_ref()?.node(id).map(|_| id))
            .is_some();
        self.selected = if valid { id } else { None };
        if !valid {
            self.cursor = None;
        }
    }

    /// Mark the session dirty (content or structure changed, not yet saved).
    pub fn mark_modified(&mut self) {
        self.dirty = true;
    }

    /// Mark the session clean after a successful save.
    pub fn mark_saved(&mut self) {
        self.dirty = false;
    }

    /// Resolved effective content for a node: shared nodes read from their master,
    /// mirroring what the editable pane renders.
    pub fn node_content(&self, id: NodeId) -> Option<&NodeContent> {
        let doc = self.doc.as_ref()?;
        let holder = resolve_holder(doc, id);
        doc.node(holder).map(|entry| &entry.content)
    }

    /// Write editor content back into the node's core entry.
    ///
    /// Shared nodes fold onto their master: the incoming content is stored on the
    /// resolved master entry, so editing a mirror alias persists to the master on
    /// save. The node must exist; the session is marked dirty on success.
    pub fn write_back_content(&mut self, id: NodeId, content: NodeContent) -> Result<(), String> {
        let doc = self
            .doc
            .as_mut()
            .ok_or_else(|| "no document open".to_string())?;
        let holder = resolve_holder(doc, id);
        let entry = doc
            .node_mut(holder)
            .ok_or_else(|| format!("node {id:?} not found"))?;
        entry.content = content;
        self.dirty = true;
        Ok(())
    }

    /// Apply a display-free text transform over the node content, preserving
    /// inline span styles, block justification and anchored objects.
    ///
    /// Case / tab-width / whitespace transforms are span-local: case and
    /// tab⇄space mapping run per span; trailing whitespace is trimmed from the
    /// last span of each block; leading-space folding applies to the first
    /// span of each block. Anchored objects are untouched.
    #[must_use]
    pub fn transform_node_content(
        content: &NodeContent,
        op: TextTransform,
        tab_width: usize,
    ) -> NodeContent {
        let blocks = content
            .blocks
            .iter()
            .map(|block| {
                let mut spans: Vec<TextSpan> = block.spans.clone();
                match op {
                    TextTransform::Lowercase
                    | TextTransform::Uppercase
                    | TextTransform::ToggleCase
                    | TextTransform::TabsToSpaces => {
                        for span in spans.iter_mut() {
                            span.text = apply_text_transform(&span.text, op, tab_width);
                        }
                    }
                    TextTransform::TrimTrailingWhitespace => {
                        if let Some(last) = spans.last_mut() {
                            last.text = last.text.trim_end_matches([' ', '\t', '\r']).to_string();
                        }
                    }
                    TextTransform::SpacesToTabs => {
                        if let Some(first) = spans.first_mut() {
                            first.text = apply_text_transform(&first.text, op, tab_width);
                        }
                    }
                }
                Block::new(block.justification, spans)
            })
            .collect::<Vec<_>>();
        NodeContent {
            blocks,
            anchors: content.anchors.clone(),
        }
    }

    /// Store the editor caret, converting the pane's 1-based line/column to
    /// the status bar's 0-based [`CursorPos`].
    pub fn set_cursor_1based(&mut self, pos: Option<(usize, usize)>) {
        self.cursor = pos.map(|(line, col)| CursorPos {
            row: line.saturating_sub(1),
            col: col.saturating_sub(1),
        });
    }

    /// Apply a tree write operation through the core operation layer.
    ///
    /// On success the selection follows the created/suggested cursor and the
    /// session is marked dirty; on failure the document is untouched.
    pub fn apply_tree_op(&mut self, op: &TreeOp) -> Result<TreeOpResult, TreeOpError> {
        let doc = self
            .doc
            .as_mut()
            .ok_or(TreeOpError::NodeNotFound(NodeId::ROOT))?;
        let ctx = TreeOpContext::default();
        let result = apply_tree_op(doc, op, &ctx)?;
        if let Some(cursor) = result.suggested_cursor.or(result.created) {
            self.selected = Some(cursor);
        } else if let Some(removed) = selection_removed(doc, self.selected, &result.affected) {
            self.selected = Some(removed);
        }
        self.dirty = true;
        Ok(result)
    }
}

/// Resolve a node to its effective data holder: follow the shared-master chain
/// onto the master entry. A missing master falls back to the shadow entry; a
/// cycle guard keeps the loop chain-safe.
fn resolve_holder(doc: &Document, id: NodeId) -> NodeId {
    let mut current = id;
    for _ in 0..64 {
        let next = crate::tree::model::data_holder(doc, current);
        if next == current {
            break;
        }
        current = next;
    }
    current
}

/// Pick a surviving cursor node after a delete/move: first preorder node that
/// still exists, falling back to `None`.
fn selection_removed(
    doc: &Document,
    current: Option<NodeId>,
    _affected: &[NodeId],
) -> Option<NodeId> {
    match current {
        Some(id) if doc.node(id).is_some() => Some(id),
        _ => doc.tree.preorder().first().copied(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ct_core::{Block, NodeContent, NodeData, NodeId, TextSpan};

    fn sample_doc() -> Document {
        let mut doc = Document::new();
        let root = doc
            .create_node(NodeId::ROOT, NodeData::new("Root"), NodeContent::default())
            .expect("root");
        let child = doc
            .create_node(root, NodeData::new("Child"), NodeContent::default())
            .expect("child");
        let sibling = doc
            .create_node(root, NodeData::new("Sibling"), NodeContent::default())
            .expect("sibling");
        let _ = child;
        let _ = sibling;
        doc
    }

    #[test]
    fn attach_selects_first_preorder_node() {
        let mut session = DocSession::new(None);
        assert!(session.document().is_none());
        let root = session.attach(sample_doc()).expect("root");
        assert_eq!(session.selected(), Some(root));
        assert!(!session.is_dirty());
    }

    #[test]
    fn write_back_content_marks_dirty() {
        let mut session = DocSession::new(Some(sample_doc()));
        let id = session.selected().expect("selected");
        session
            .write_back_content(id, NodeContent::default())
            .expect("write back");
        assert!(session.is_dirty());
        session.mark_saved();
        assert!(!session.is_dirty());
    }

    #[test]
    fn shared_node_write_back_persists_to_master_roundtrip() {
        let mut doc = Document::new();
        let root = doc
            .create_node(NodeId::ROOT, NodeData::new("Root"), NodeContent::default())
            .expect("root");
        let master = doc
            .create_node(
                root,
                NodeData::new("Master"),
                NodeContent::from_plain_text("original"),
            )
            .expect("master");
        let alias = doc
            .create_node(root, NodeData::new("Alias"), NodeContent::default())
            .expect("alias");
        doc.node_mut(alias).unwrap().shared_master_id = Some(master);

        let mut session = DocSession::new(Some(doc));
        let content = NodeContent {
            blocks: vec![Block::new(
                None,
                vec![TextSpan::plain("marker persisted on master")],
            )],
            anchors: Vec::new(),
        };
        session
            .write_back_content(alias, content)
            .expect("write back to alias");

        // The mutation lands on the master entry, leaving the alias shadow empty.
        let master_entry = session.document().unwrap().node(master).unwrap();
        assert!(master_entry.content.blocks.iter().any(|b| {
            b.spans
                .iter()
                .any(|s| s.text.contains("marker persisted on master"))
        }));
        let alias_entry = session.document().unwrap().node(alias).unwrap();
        assert!(alias_entry.content.blocks.is_empty());

        // Persist through the ctd backend and reload: the master content survives.
        let out = std::env::temp_dir().join(format!("ct-t10-shared-{}.ctd", std::process::id()));
        ct_storage::ctd::save_ctd(&out, session.document().unwrap()).expect("save ctd");
        let reloaded = ct_storage::ctd::load_ctd(&out)
            .expect("reload ctd")
            .document;
        let re_master = reloaded.node(master).expect("master survives reload");
        assert!(re_master.content.blocks.iter().any(|b| {
            b.spans
                .iter()
                .any(|s| s.text.contains("marker persisted on master"))
        }));
        let re_alias = reloaded.node(alias).expect("alias survives reload");
        assert_eq!(re_alias.shared_master_id, Some(master));
        let _ = std::fs::remove_file(&out);
    }

    #[test]
    fn cursor_converts_to_zero_based() {
        let mut session = DocSession::new(Some(sample_doc()));
        session.set_cursor_1based(Some((3, 7)));
        assert_eq!(session.cursor(), Some(CursorPos { row: 2, col: 6 }));
        session.set_cursor_1based(None);
        assert!(session.cursor().is_none());
    }

    #[test]
    fn tree_op_adds_child_and_selects_it() {
        let mut session = DocSession::new(Some(sample_doc()));
        let root = session.selected().expect("root");
        let op = TreeOp::AddChild { target: root };
        let result = session.apply_tree_op(&op).expect("add child");
        assert!(result.created.is_some());
        assert_eq!(session.selected(), result.created);
        assert!(session.is_dirty());
    }

    #[test]
    fn unknown_node_write_back_errors() {
        let mut session = DocSession::new(Some(sample_doc()));
        let missing = NodeId::new(999_999);
        assert!(
            session
                .write_back_content(missing, NodeContent::default())
                .is_err()
        );
    }
}

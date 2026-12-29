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

use ct_core::{Document, NodeContent, NodeId};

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
    pub fn selected_editable(&self) -> bool {
        self.selected
            .and_then(|id| self.doc.as_ref()?.node(id))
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

    /// Write editor content back into the selected node's core entry.
    ///
    /// The node must exist; the session is marked dirty on success.
    pub fn write_back_content(&mut self, id: NodeId, content: NodeContent) -> Result<(), String> {
        let entry = self
            .doc
            .as_mut()
            .ok_or_else(|| "no document open".to_string())?
            .node_mut(id)
            .ok_or_else(|| format!("node {id:?} not found"))?;
        entry.content = content;
        self.dirty = true;
        Ok(())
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
    use ct_core::{NodeContent, NodeData};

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

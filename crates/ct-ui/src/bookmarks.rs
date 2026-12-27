//! Bookmark model, menu entries and command intent mapping (spec §4).
//!
//! The truth lives in [`Document.bookmarks`] (`Bookmark { node_id, sequence }`,
//! canonical order `Document::sorted_bookmarks()`). This module owns the
//! idempotent add/remove decisions and the menu-entry projection.
//!
//! M4 read-only wave boundary (OBS-1): the functions here return *mutation
//! descriptors* rather than writing the document; the in-memory
//! [`BookmarkSet`] mirrors the upstream plain-id list for the eventual apply
//! side. Persisted write wiring (and any `ct-core` helper methods) is deferred
//! to the OBS-1 decision.

use ct_core::{Document, NodeId};

/// Idempotent bookmark add/remove failure (spec §4.2: duplicates / absent
/// ids are rejected, not duplicated).
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum BookmarkError {
    /// The node is already bookmarked.
    #[error("node {0} is already bookmarked")]
    AlreadyBookmarked(NodeId),
    /// The node is not bookmarked.
    #[error("node {0} is not bookmarked")]
    NotBookmarked(NodeId),
}

/// Whether a node id appears in the document's bookmark list.
pub fn is_bookmarked(doc: &Document, id: NodeId) -> bool {
    doc.bookmarks.iter().any(|b| b.node_id == id)
}

/// Canonical bookmark node ids, ordered by `(node_id, sequence)` (spec §4.1).
pub fn bookmarked_ids(doc: &Document) -> Vec<NodeId> {
    doc.sorted_bookmarks()
        .into_iter()
        .map(|b| b.node_id)
        .collect()
}

/// Mutation descriptor produced by an idempotent add/remove decision.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BookmarkMutation {
    /// Add a bookmark with the allocated 1-based sequence.
    Add { node_id: NodeId, sequence: i64 },
    /// Remove the bookmark for the node.
    Remove { node_id: NodeId },
}

/// Decide an add bookmark; reject duplicates (upstream `bookmarks_add`
/// returns `false` when the id is already present).
pub fn plan_add(doc: &Document, id: NodeId) -> Result<BookmarkMutation, BookmarkError> {
    if is_bookmarked(doc, id) {
        return Err(BookmarkError::AlreadyBookmarked(id));
    }
    let sequence = doc
        .bookmarks
        .iter()
        .map(|b| b.sequence)
        .max()
        .unwrap_or(0)
        .saturating_add(1);
    Ok(BookmarkMutation::Add {
        node_id: id,
        sequence,
    })
}

/// Decide a remove; reject absent ids (upstream `bookmarks_remove` returns
/// `false` when the id is not present).
pub fn plan_remove(doc: &Document, id: NodeId) -> Result<BookmarkMutation, BookmarkError> {
    if !is_bookmarked(doc, id) {
        return Err(BookmarkError::NotBookmarked(id));
    }
    Ok(BookmarkMutation::Remove { node_id: id })
}

/// A bookmark menu entry; nodes that have been deleted are kept but flagged so
/// the menu can skip or mark them without panicking (spec §4.3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookmarkEntry {
    pub node_id: NodeId,
    pub label: String,
    pub missing: bool,
}

/// Build the bookmark menu entries in canonical order.
///
/// `name_of` resolves a node name; it returns `None` when the node no longer
/// exists (shared-master name resolution is handled by the caller's closure).
/// Both the top-level Bookmarks menu and the Tree → Bookmarks submenu consume
/// the same entries, so they stay same-order and same-labeled (spec §4.2).
pub fn menu_entries(
    doc: &Document,
    name_of: impl Fn(NodeId) -> Option<String>,
) -> Vec<BookmarkEntry> {
    let mut out = Vec::new();
    for id in bookmarked_ids(doc) {
        match name_of(id) {
            Some(name) => out.push(BookmarkEntry {
                node_id: id,
                label: name,
                missing: false,
            }),
            None => out.push(BookmarkEntry {
                node_id: id,
                label: String::new(),
                missing: true,
            }),
        }
    }
    out
}

/// In-memory bookmark id list, equivalent to the upstream treestore plain-id
/// list (`_bookmarks`). Add/remove return whether the list actually changed,
/// matching upstream `bookmarks_add`/`bookmarks_remove` bool semantics.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BookmarkSet {
    ids: Vec<NodeId>,
}

impl BookmarkSet {
    /// Build an empty set.
    pub fn new() -> Self {
        Self::default()
    }

    /// Mirror the document's bookmark ids (file order; canonical order is
    /// projected by [`bookmarked_ids`]).
    pub fn from_document(doc: &Document) -> Self {
        Self {
            ids: doc.bookmarks.iter().map(|b| b.node_id).collect(),
        }
    }

    /// Whether the id is present.
    pub fn contains(&self, id: NodeId) -> bool {
        self.ids.contains(&id)
    }

    /// Add the id; returns `false` when it was already present (no change).
    pub fn add(&mut self, id: NodeId) -> bool {
        if self.contains(id) {
            return false;
        }
        self.ids.push(id);
        true
    }

    /// Remove the id; returns `false` when it was absent (no change).
    pub fn remove(&mut self, id: NodeId) -> bool {
        let Some(pos) = self.ids.iter().position(|x| *x == id) else {
            return false;
        };
        self.ids.remove(pos);
        true
    }

    /// Number of bookmarked ids.
    pub fn len(&self) -> usize {
        self.ids.len()
    }

    /// Whether the set is empty.
    pub fn is_empty(&self) -> bool {
        self.ids.is_empty()
    }

    /// Snapshot of the stored ids.
    pub fn ids(&self) -> &[NodeId] {
        &self.ids
    }
}

/// Bookmark command intent (spec §4.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BookmarkCommand {
    /// Add bookmark (`Ctrl+Shift+K`).
    Add,
    /// Remove bookmark (`Shift+Alt+K`).
    Remove,
    /// Open the bookmark management dialog (deferred, OBS-3).
    Manage,
}

/// Map an upstream command id to the bookmark command, if recognized.
pub fn command_for_id(id: &str) -> Option<BookmarkCommand> {
    match id {
        "node_bookmark" => Some(BookmarkCommand::Add),
        "node_unbookmark" => Some(BookmarkCommand::Remove),
        "handle_bookmarks" => Some(BookmarkCommand::Manage),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ct_core::{Bookmark, NodeContent, NodeData, NodeEntry, NodeId, NodeTree};

    fn doc_with(bookmarks: Vec<Bookmark>) -> Document {
        Document {
            bookmarks,
            ..Document::default()
        }
    }

    #[test]
    fn add_rejects_duplicates_and_allocates_sequence() {
        let doc = doc_with(vec![Bookmark::new(NodeId::new(3), 1)]);
        let add = plan_add(&doc, NodeId::new(7)).expect("fresh add");
        match add {
            BookmarkMutation::Add { node_id, sequence } => {
                assert_eq!(node_id.raw(), 7);
                assert_eq!(sequence, 2);
            }
            other => panic!("expected add, got {other:?}"),
        }
        assert_eq!(
            plan_add(&doc, NodeId::new(3)),
            Err(BookmarkError::AlreadyBookmarked(NodeId::new(3)))
        );
    }

    #[test]
    fn remove_rejects_absent() {
        let doc = doc_with(vec![Bookmark::new(NodeId::new(3), 1)]);
        assert!(plan_remove(&doc, NodeId::new(3)).is_ok());
        assert_eq!(
            plan_remove(&doc, NodeId::new(9)),
            Err(BookmarkError::NotBookmarked(NodeId::new(9)))
        );
    }

    #[test]
    fn canonical_order_follows_node_id_then_sequence() {
        let doc = doc_with(vec![
            Bookmark::new(NodeId::new(5), 1),
            Bookmark::new(NodeId::new(2), 2),
            Bookmark::new(NodeId::new(2), 1),
        ]);
        assert_eq!(
            bookmarked_ids(&doc),
            vec![NodeId::new(2), NodeId::new(2), NodeId::new(5)]
        );
    }

    #[test]
    fn menu_entries_resolve_names_and_flag_missing() {
        let doc = doc_with(vec![
            Bookmark::new(NodeId::new(2), 1),
            Bookmark::new(NodeId::new(9), 1),
        ]);
        let entries = menu_entries(&doc, |id| match id.raw() {
            2 => Some("Alpha".to_string()),
            _ => None,
        });
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].label, "Alpha");
        assert!(!entries[0].missing);
        assert!(entries[1].missing);
    }

    #[test]
    fn bookmarkset_idempotent() {
        let mut set = BookmarkSet::new();
        assert!(set.add(NodeId::new(1)));
        assert!(!set.add(NodeId::new(1)));
        assert!(set.remove(NodeId::new(1)));
        assert!(!set.remove(NodeId::new(1)));
        assert!(set.is_empty());
    }

    #[test]
    fn command_ids_map() {
        assert_eq!(command_for_id("node_bookmark"), Some(BookmarkCommand::Add));
        assert_eq!(
            command_for_id("node_unbookmark"),
            Some(BookmarkCommand::Remove)
        );
        assert_eq!(
            command_for_id("handle_bookmarks"),
            Some(BookmarkCommand::Manage)
        );
        assert_eq!(command_for_id("save"), None);
    }

    #[test]
    fn from_document_snapshot() {
        let doc = doc_with(vec![Bookmark::new(NodeId::new(3), 1)]);
        let set = BookmarkSet::from_document(&doc);
        assert!(set.contains(NodeId::new(3)));
        assert_eq!(set.len(), 1);
    }

    // Keep NodeTree/NodeEntry referenced so the fixture shape matches core.
    #[allow(dead_code)]
    fn entry() -> NodeEntry {
        NodeEntry::new(NodeData::new("x"), NodeContent::default())
    }
    #[allow(dead_code)]
    fn tree() -> NodeTree {
        NodeTree::new()
    }
}

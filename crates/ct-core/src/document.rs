//! Document wrapper, node tree storage, shared-master placement, and bookmarks.

use std::collections::BTreeMap;

use crate::{CoreError, NodeContent, NodeData, NodeId};

/// Storage container kind a document originated from or is saved as.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StorageKind {
    /// SQLite single-file `.ctb`.
    Ctb,
    /// XML single-file `.ctd`.
    Ctd,
    /// Encrypted 7z `.ctx`.
    Ctx,
    /// Encrypted 7z `.ctz`.
    Ctz,
    /// Directory-based multifile storage.
    MultiFile,
}

impl StorageKind {
    /// Canonical token used by canonical dump (`ctb`, `ctd`, `ctx`, `ctz`, `multifile`).
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ctb => "ctb",
            Self::Ctd => "ctd",
            Self::Ctx => "ctx",
            Self::Ctz => "ctz",
            Self::MultiFile => "multifile",
        }
    }

    /// Parse a canonical token.
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "ctb" => Some(Self::Ctb),
            "ctd" => Some(Self::Ctd),
            "ctx" => Some(Self::Ctx),
            "ctz" => Some(Self::Ctz),
            "multifile" => Some(Self::MultiFile),
            _ => None,
        }
    }
}

/// A single node's metadata, content, and shared-master placement.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NodeEntry {
    /// The 14 semantic metadata fields for this node.
    pub data: NodeData,
    /// Text blocks/spans and anchored objects for this node.
    pub content: NodeContent,
    /// `children.master_id` when this is a shared node referencing a master.
    ///
    /// `None` maps upstream `NULL`/`0` (not shared); `Some(master)` maps a
    /// positive `master_id`. When set, readers treat `data`/`content` as
    /// inherited from the master node, as documented in `core-model.md`.
    pub shared_master_id: Option<NodeId>,
}

impl NodeEntry {
    /// Create a non-shared entry.
    pub fn new(data: NodeData, content: NodeContent) -> Self {
        Self {
            data,
            content,
            shared_master_id: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct NodeSlot {
    entry: NodeEntry,
    parent: NodeId,
    children: Vec<NodeId>,
}

/// Ordered node tree keyed by [`NodeId`].
///
/// `NodeId::ROOT` is implicit and owns [`NodeTree::children_of(NodeId::ROOT)`].
/// Child order defines the upstream `children.sequence` (1-based).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NodeTree {
    nodes: BTreeMap<NodeId, NodeSlot>,
    root_children: Vec<NodeId>,
}

impl NodeTree {
    /// Create an empty tree containing only the implicit root.
    pub fn new() -> Self {
        Self::default()
    }

    /// Number of real nodes (excluding the implicit root).
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    /// Whether the tree has no real nodes.
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    /// Whether a real node with `id` exists (the root is never stored).
    pub fn contains(&self, id: NodeId) -> bool {
        self.nodes.contains_key(&id)
    }

    /// Immutable access to a node entry.
    pub fn get(&self, id: NodeId) -> Option<&NodeEntry> {
        self.nodes.get(&id).map(|slot| &slot.entry)
    }

    /// Mutable access to a node entry.
    pub fn get_mut(&mut self, id: NodeId) -> Option<&mut NodeEntry> {
        self.nodes.get_mut(&id).map(|slot| &mut slot.entry)
    }

    /// Iterate over `(NodeId, &NodeEntry)` in ascending id order.
    pub fn nodes(&self) -> impl Iterator<Item = (NodeId, &NodeEntry)> {
        self.nodes.iter().map(|(id, slot)| (*id, &slot.entry))
    }

    /// Iterate over node ids in ascending id order.
    pub fn node_ids(&self) -> impl Iterator<Item = NodeId> + '_ {
        self.nodes.keys().copied()
    }

    /// Next automatically allocated node id (`max + 1`, at least `1`).
    pub fn next_node_id(&self) -> NodeId {
        let max = self
            .nodes
            .keys()
            .map(|id| id.raw())
            .filter(|raw| *raw > 0)
            .max()
            .unwrap_or(0);
        NodeId::new(max.saturating_add(1))
    }

    /// Depth-first preorder ids starting from the root's children.
    pub fn preorder(&self) -> Vec<NodeId> {
        let mut out = Vec::with_capacity(self.nodes.len());
        for child in &self.root_children {
            Self::push_preorder(self, *child, &mut out);
        }
        out
    }

    fn push_preorder(tree: &Self, id: NodeId, out: &mut Vec<NodeId>) {
        out.push(id);
        if let Some(slot) = tree.nodes.get(&id) {
            for child in &slot.children {
                Self::push_preorder(tree, *child, out);
            }
        }
    }

    /// Child ids of `parent`, in sibling order. `NodeId::ROOT` is valid.
    pub fn children_of(&self, parent: NodeId) -> Result<&[NodeId], CoreError> {
        if parent.is_root() {
            return Ok(&self.root_children);
        }
        self.nodes
            .get(&parent)
            .map(|slot| slot.children.as_slice())
            .ok_or(CoreError::NodeNotFound(parent))
    }

    /// Parent id of `id`; top-level nodes return `NodeId::ROOT`.
    pub fn parent_of(&self, id: NodeId) -> Result<NodeId, CoreError> {
        if id.is_root() {
            return Err(CoreError::RootNotMutable);
        }
        if id.raw() < 0 {
            return Err(CoreError::InvalidNodeId(id));
        }
        self.nodes
            .get(&id)
            .map(|slot| slot.parent)
            .ok_or(CoreError::NodeNotFound(id))
    }

    /// 1-based sequence of `id` among its siblings (upstream `children.sequence`).
    pub fn sequence_of(&self, id: NodeId) -> Result<i64, CoreError> {
        if id.is_root() {
            return Err(CoreError::RootNotMutable);
        }
        if id.raw() < 0 {
            return Err(CoreError::InvalidNodeId(id));
        }
        let slot = self.nodes.get(&id).ok_or(CoreError::NodeNotFound(id))?;
        let siblings = if slot.parent.is_root() {
            &self.root_children
        } else {
            &self
                .nodes
                .get(&slot.parent)
                .ok_or(CoreError::NodeNotFound(slot.parent))?
                .children
        };
        let index = siblings
            .iter()
            .position(|sibling| *sibling == id)
            .ok_or(CoreError::NodeNotFound(id))?;
        Ok(index as i64 + 1)
    }

    /// Insert an existing entry with an explicit id at `index` under `parent`.
    ///
    /// `index == children.len()` appends. `index > children.len()` returns
    /// [`CoreError::ChildIndexOutOfBounds`].
    pub fn insert_child(
        &mut self,
        parent: NodeId,
        index: usize,
        id: NodeId,
        entry: NodeEntry,
    ) -> Result<(), CoreError> {
        self.validate_parent(parent)?;
        self.validate_new_id(id)?;

        let len = self.children_of(parent)?.len();
        if index > len {
            return Err(CoreError::ChildIndexOutOfBounds { parent, index, len });
        }

        if parent.is_root() {
            self.root_children.insert(index, id);
        } else if let Some(slot) = self.nodes.get_mut(&parent) {
            slot.children.insert(index, id);
        }
        self.nodes.insert(
            id,
            NodeSlot {
                entry,
                parent,
                children: Vec::new(),
            },
        );
        Ok(())
    }

    /// Append an existing entry with an explicit id under `parent`.
    pub fn append_child(
        &mut self,
        parent: NodeId,
        id: NodeId,
        entry: NodeEntry,
    ) -> Result<(), CoreError> {
        let index = self.children_of(parent)?.len();
        self.insert_child(parent, index, id, entry)
    }

    /// Allocate the next id and append a new node under `parent`.
    pub fn create_node(
        &mut self,
        parent: NodeId,
        data: NodeData,
        content: NodeContent,
    ) -> Result<NodeId, CoreError> {
        self.validate_parent(parent)?;
        let index = self.children_of(parent)?.len();
        self.create_node_at(parent, index, data, content)
    }

    /// Allocate the next id and create a new node at `index` under `parent`.
    pub fn create_node_at(
        &mut self,
        parent: NodeId,
        index: usize,
        data: NodeData,
        content: NodeContent,
    ) -> Result<NodeId, CoreError> {
        self.validate_parent(parent)?;
        let id = self.next_node_id();
        self.insert_child(parent, index, id, NodeEntry::new(data, content))?;
        Ok(id)
    }

    /// Remove `id` and its whole subtree; returns removed ids in preorder.
    pub fn remove_subtree(&mut self, id: NodeId) -> Result<Vec<NodeId>, CoreError> {
        if id.is_root() {
            return Err(CoreError::RootNotMutable);
        }
        if id.raw() < 0 {
            return Err(CoreError::InvalidNodeId(id));
        }
        let parent = self
            .nodes
            .get(&id)
            .map(|slot| slot.parent)
            .ok_or(CoreError::NodeNotFound(id))?;

        if parent.is_root() {
            self.root_children.retain(|child| *child != id);
        } else if let Some(parent_slot) = self.nodes.get_mut(&parent) {
            parent_slot.children.retain(|child| *child != id);
        }

        let mut removed = Vec::new();
        Self::take_subtree(self, id, &mut removed);
        Ok(removed)
    }

    fn take_subtree(tree: &mut Self, id: NodeId, removed: &mut Vec<NodeId>) {
        removed.push(id);
        let children = tree
            .nodes
            .remove(&id)
            .map(|slot| slot.children)
            .unwrap_or_default();
        for child in children {
            Self::take_subtree(tree, child, removed);
        }
    }

    /// Move `id` below `new_parent` at `index` in the destination sibling list.
    ///
    /// `index` is interpreted after detaching `id` from its old parent (so
    /// reordering within the same parent works with the destination position).
    pub fn move_node(
        &mut self,
        id: NodeId,
        new_parent: NodeId,
        index: usize,
    ) -> Result<(), CoreError> {
        if id.is_root() {
            return Err(CoreError::RootNotMutable);
        }
        if id.raw() < 0 {
            return Err(CoreError::InvalidNodeId(id));
        }
        let old_parent = self
            .nodes
            .get(&id)
            .map(|slot| slot.parent)
            .ok_or(CoreError::NodeNotFound(id))?;
        self.validate_parent(new_parent)?;
        self.validate_no_cycle(id, new_parent)?;

        let dest_len = self.children_of(new_parent)?.len();
        let dest_len_after_detach = if new_parent == old_parent {
            dest_len.saturating_sub(1)
        } else {
            dest_len
        };
        if index > dest_len_after_detach {
            return Err(CoreError::ChildIndexOutOfBounds {
                parent: new_parent,
                index,
                len: dest_len_after_detach,
            });
        }

        if old_parent.is_root() {
            self.root_children.retain(|child| *child != id);
        } else if let Some(slot) = self.nodes.get_mut(&old_parent) {
            slot.children.retain(|child| *child != id);
        }

        if new_parent.is_root() {
            self.root_children.insert(index, id);
        } else if let Some(slot) = self.nodes.get_mut(&new_parent) {
            slot.children.insert(index, id);
        }
        if let Some(slot) = self.nodes.get_mut(&id) {
            slot.parent = new_parent;
        }
        Ok(())
    }

    fn validate_parent(&self, parent: NodeId) -> Result<(), CoreError> {
        if parent.is_root() {
            return Ok(());
        }
        if parent.raw() < 0 {
            return Err(CoreError::InvalidNodeId(parent));
        }
        if self.nodes.contains_key(&parent) {
            Ok(())
        } else {
            Err(CoreError::NodeNotFound(parent))
        }
    }

    fn validate_new_id(&self, id: NodeId) -> Result<(), CoreError> {
        if id.raw() <= 0 {
            return Err(CoreError::InvalidNodeId(id));
        }
        if self.nodes.contains_key(&id) {
            return Err(CoreError::DuplicateNodeId(id));
        }
        Ok(())
    }

    fn validate_no_cycle(&self, id: NodeId, new_parent: NodeId) -> Result<(), CoreError> {
        let mut cursor = new_parent;
        while !cursor.is_root() {
            if cursor == id {
                return Err(CoreError::WouldCreateCycle {
                    node: id,
                    new_parent,
                });
            }
            cursor = self
                .nodes
                .get(&cursor)
                .map(|slot| slot.parent)
                .ok_or(CoreError::NodeNotFound(cursor))?;
        }
        Ok(())
    }
}

/// A bookmark entry (`bookmark.node_id`, `bookmark.sequence`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Bookmark {
    /// Target node id.
    pub node_id: NodeId,
    /// 1-based bookmark sequence.
    pub sequence: i64,
}

impl Bookmark {
    /// Create a bookmark entry.
    pub const fn new(node_id: NodeId, sequence: i64) -> Self {
        Self { node_id, sequence }
    }
}

/// A CherryTree document: a node tree, bookmarks, and optional source kind.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Document {
    /// Ordered node tree.
    pub tree: NodeTree,
    /// Bookmark entries in file order; use [`Document::sorted_bookmarks`] for
    /// canonical ordering.
    pub bookmarks: Vec<Bookmark>,
    /// Storage kind this document came from, if known.
    pub storage_kind: Option<StorageKind>,
}

impl Document {
    /// Create an empty document with unknown storage kind.
    pub fn new() -> Self {
        Self::default()
    }

    /// Create an empty document tagged with a storage kind.
    pub fn with_storage_kind(storage_kind: StorageKind) -> Self {
        Self {
            storage_kind: Some(storage_kind),
            ..Self::default()
        }
    }

    /// Allocate the next node id and append a node under `parent`.
    pub fn create_node(
        &mut self,
        parent: NodeId,
        data: NodeData,
        content: NodeContent,
    ) -> Result<NodeId, CoreError> {
        self.tree.create_node(parent, data, content)
    }

    /// Immutable node lookup.
    pub fn node(&self, id: NodeId) -> Option<&NodeEntry> {
        self.tree.get(id)
    }

    /// Mutable node lookup.
    pub fn node_mut(&mut self, id: NodeId) -> Option<&mut NodeEntry> {
        self.tree.get_mut(id)
    }

    /// Bookmarks sorted by `(node_id, sequence)` per canonical-dump §3.
    pub fn sorted_bookmarks(&self) -> Vec<Bookmark> {
        let mut bookmarks = self.bookmarks.clone();
        bookmarks.sort_unstable();
        bookmarks
    }
}

#[cfg(test)]
mod tests {
    use super::{Bookmark, Document, NodeEntry, NodeTree, StorageKind};
    use crate::{CoreError, NodeContent, NodeData, NodeId};

    fn entry(name: &str) -> NodeEntry {
        NodeEntry::new(NodeData::new(name), NodeContent::from_plain_text(name))
    }

    #[test]
    fn empty_tree_and_document_invariants() {
        let tree = NodeTree::new();
        assert!(tree.is_empty());
        assert_eq!(tree.len(), 0);
        assert!(!tree.contains(NodeId::ROOT));
        assert_eq!(tree.children_of(NodeId::ROOT).unwrap(), &[] as &[NodeId]);
        assert_eq!(tree.preorder(), Vec::<NodeId>::new());
        assert_eq!(tree.next_node_id(), NodeId::new(1));

        let doc = Document::new();
        assert!(doc.tree.is_empty());
        assert!(doc.bookmarks.is_empty());
        assert_eq!(doc.storage_kind, None);
    }

    #[test]
    fn create_node_allocates_ids_and_preserves_order() {
        let mut doc = Document::new();
        let a = doc
            .create_node(
                NodeId::ROOT,
                NodeData::new("A"),
                NodeContent::from_plain_text("a"),
            )
            .unwrap();
        let b = doc
            .create_node(
                NodeId::ROOT,
                NodeData::new("B"),
                NodeContent::from_plain_text("b"),
            )
            .unwrap();
        let c = doc
            .create_node(a, NodeData::new("C"), NodeContent::from_plain_text("c"))
            .unwrap();
        assert_eq!((a, b, c), (NodeId::new(1), NodeId::new(2), NodeId::new(3)));
        assert_eq!(doc.tree.len(), 3);
        assert_eq!(doc.tree.children_of(NodeId::ROOT).unwrap(), &[a, b]);
        assert_eq!(doc.tree.children_of(a).unwrap(), &[c]);
        assert_eq!(doc.tree.parent_of(a).unwrap(), NodeId::ROOT);
        assert_eq!(doc.tree.parent_of(c).unwrap(), a);
        assert_eq!(doc.tree.sequence_of(a).unwrap(), 1);
        assert_eq!(doc.tree.sequence_of(b).unwrap(), 2);
        assert_eq!(doc.tree.sequence_of(c).unwrap(), 1);
        assert_eq!(doc.tree.preorder(), vec![a, c, b]);
        assert_eq!(doc.node(c).unwrap().data.name, "C");
        assert_eq!(doc.node(c).unwrap().content.plain_text(), "c");
    }

    #[test]
    fn insert_child_validates_ids_parent_and_index() {
        let mut tree = NodeTree::new();
        tree.insert_child(NodeId::ROOT, 0, NodeId::new(1), entry("A"))
            .unwrap();
        assert_eq!(tree.children_of(NodeId::ROOT).unwrap(), &[NodeId::new(1)]);

        assert_eq!(
            tree.insert_child(NodeId::ROOT, 0, NodeId::new(1), entry("dup")),
            Err(CoreError::DuplicateNodeId(NodeId::new(1)))
        );
        assert_eq!(
            tree.insert_child(NodeId::ROOT, 0, NodeId::ROOT, entry("root")),
            Err(CoreError::InvalidNodeId(NodeId::ROOT))
        );
        assert_eq!(
            tree.insert_child(NodeId::ROOT, 0, NodeId::new(-3), entry("neg")),
            Err(CoreError::InvalidNodeId(NodeId::new(-3)))
        );
        assert_eq!(
            tree.insert_child(NodeId::new(99), 0, NodeId::new(2), entry("B")),
            Err(CoreError::NodeNotFound(NodeId::new(99)))
        );
        assert_eq!(
            tree.insert_child(NodeId::ROOT, 2, NodeId::new(2), entry("B")),
            Err(CoreError::ChildIndexOutOfBounds {
                parent: NodeId::ROOT,
                index: 2,
                len: 1,
            })
        );

        tree.insert_child(NodeId::ROOT, 0, NodeId::new(2), entry("B"))
            .unwrap();
        assert_eq!(
            tree.children_of(NodeId::ROOT).unwrap(),
            &[NodeId::new(2), NodeId::new(1)]
        );
        assert_eq!(tree.sequence_of(NodeId::new(2)).unwrap(), 1);
        assert_eq!(tree.sequence_of(NodeId::new(1)).unwrap(), 2);
    }

    #[test]
    fn create_node_at_inserts_in_requested_sibling_position() {
        let mut tree = NodeTree::new();
        let a = tree
            .create_node(NodeId::ROOT, NodeData::new("A"), NodeContent::new())
            .unwrap();
        let b = tree
            .create_node(NodeId::ROOT, NodeData::new("B"), NodeContent::new())
            .unwrap();
        assert_eq!((a, b), (NodeId::new(1), NodeId::new(2)));
        let c = tree
            .create_node_at(NodeId::ROOT, 1, NodeData::new("C"), NodeContent::new())
            .unwrap();
        assert_eq!(c, NodeId::new(3));
        assert_eq!(tree.children_of(NodeId::ROOT).unwrap(), &[a, c, b]);
        assert_eq!(tree.sequence_of(c).unwrap(), 2);
    }

    #[test]
    fn move_node_reorders_and_reparents() {
        let mut tree = NodeTree::new();
        let a = tree
            .create_node(NodeId::ROOT, NodeData::new("A"), NodeContent::new())
            .unwrap();
        let b = tree
            .create_node(NodeId::ROOT, NodeData::new("B"), NodeContent::new())
            .unwrap();
        let c = tree
            .create_node(NodeId::ROOT, NodeData::new("C"), NodeContent::new())
            .unwrap();
        let d = tree
            .create_node(a, NodeData::new("D"), NodeContent::new())
            .unwrap();

        // Reorder within root: [a,b,c] -> move a to index 2 -> [b,c,a]
        tree.move_node(a, NodeId::ROOT, 2).unwrap();
        assert_eq!(tree.children_of(NodeId::ROOT).unwrap(), &[b, c, a]);
        assert_eq!(tree.sequence_of(a).unwrap(), 3);
        assert_eq!(tree.parent_of(d).unwrap(), a);

        // Reparent c below b at index 0.
        tree.move_node(c, b, 0).unwrap();
        assert_eq!(tree.children_of(NodeId::ROOT).unwrap(), &[b, a]);
        assert_eq!(tree.children_of(b).unwrap(), &[c]);
        assert_eq!(tree.parent_of(c).unwrap(), b);
        assert_eq!(tree.sequence_of(c).unwrap(), 1);

        // Move c back to top-level append.
        let len = tree.children_of(NodeId::ROOT).unwrap().len();
        tree.move_node(c, NodeId::ROOT, len).unwrap();
        assert_eq!(tree.children_of(NodeId::ROOT).unwrap(), &[b, a, c]);
        assert_eq!(tree.parent_of(c).unwrap(), NodeId::ROOT);
    }

    #[test]
    fn move_node_rejects_cycles_and_bad_bounds() {
        let mut tree = NodeTree::new();
        let a = tree
            .create_node(NodeId::ROOT, NodeData::new("A"), NodeContent::new())
            .unwrap();
        let b = tree
            .create_node(a, NodeData::new("B"), NodeContent::new())
            .unwrap();
        let c = tree
            .create_node(b, NodeData::new("C"), NodeContent::new())
            .unwrap();

        assert_eq!(
            tree.move_node(a, a, 0),
            Err(CoreError::WouldCreateCycle {
                node: a,
                new_parent: a
            })
        );
        assert_eq!(
            tree.move_node(a, b, 0),
            Err(CoreError::WouldCreateCycle {
                node: a,
                new_parent: b
            })
        );
        assert_eq!(
            tree.move_node(a, c, 0),
            Err(CoreError::WouldCreateCycle {
                node: a,
                new_parent: c
            })
        );

        // Root has one child (a). Moving a under root accepts index 0 after detach.
        assert_eq!(
            tree.move_node(a, NodeId::ROOT, 1),
            Err(CoreError::ChildIndexOutOfBounds {
                parent: NodeId::ROOT,
                index: 1,
                len: 0,
            })
        );
        // Structure unchanged after rejected moves.
        assert_eq!(tree.children_of(NodeId::ROOT).unwrap(), &[a]);
        assert_eq!(tree.children_of(a).unwrap(), &[b]);
        assert_eq!(tree.children_of(b).unwrap(), &[c]);
        assert_eq!(tree.parent_of(a).unwrap(), NodeId::ROOT);

        assert_eq!(
            tree.move_node(NodeId::ROOT, NodeId::ROOT, 0),
            Err(CoreError::RootNotMutable)
        );
        assert_eq!(
            tree.move_node(NodeId::new(99), NodeId::ROOT, 0),
            Err(CoreError::NodeNotFound(NodeId::new(99)))
        );
        assert_eq!(
            tree.move_node(a, NodeId::new(99), 0),
            Err(CoreError::NodeNotFound(NodeId::new(99)))
        );
    }

    #[test]
    fn remove_subtree_detaches_and_returns_preorder() {
        let mut tree = NodeTree::new();
        let a = tree
            .create_node(NodeId::ROOT, NodeData::new("A"), NodeContent::new())
            .unwrap();
        let b = tree
            .create_node(NodeId::ROOT, NodeData::new("B"), NodeContent::new())
            .unwrap();
        let c = tree
            .create_node(a, NodeData::new("C"), NodeContent::new())
            .unwrap();
        let d = tree
            .create_node(c, NodeData::new("D"), NodeContent::new())
            .unwrap();

        let removed = tree.remove_subtree(a).unwrap();
        assert_eq!(removed, vec![a, c, d]);
        assert_eq!(tree.children_of(NodeId::ROOT).unwrap(), &[b]);
        assert_eq!(tree.len(), 1);
        assert!(!tree.contains(a));
        assert!(!tree.contains(c));
        assert!(!tree.contains(d));
        assert_eq!(tree.children_of(b).unwrap(), &[b][..0]);

        assert_eq!(
            tree.remove_subtree(NodeId::ROOT),
            Err(CoreError::RootNotMutable)
        );
        assert_eq!(tree.remove_subtree(a), Err(CoreError::NodeNotFound(a)));

        // Removed ids may be reused explicitly once absent.
        tree.append_child(NodeId::ROOT, a, entry("A again"))
            .unwrap();
        assert_eq!(tree.children_of(NodeId::ROOT).unwrap(), &[b, a]);
        assert_eq!(tree.len(), 2);
    }

    #[test]
    fn shared_master_and_bookmarks_are_exposed() {
        let mut doc = Document::with_storage_kind(StorageKind::Ctb);
        let a = doc
            .create_node(
                NodeId::ROOT,
                NodeData::new("A"),
                NodeContent::from_plain_text("a"),
            )
            .unwrap();
        let b = doc
            .create_node(
                NodeId::ROOT,
                NodeData::new("B"),
                NodeContent::from_plain_text("b"),
            )
            .unwrap();
        doc.node_mut(b).unwrap().shared_master_id = Some(a);
        assert_eq!(doc.node(b).unwrap().shared_master_id, Some(a));
        assert_eq!(doc.node(a).unwrap().shared_master_id, None);

        doc.bookmarks.push(Bookmark::new(b, 2));
        doc.bookmarks.push(Bookmark::new(a, 1));
        assert_eq!(
            doc.sorted_bookmarks(),
            vec![Bookmark::new(a, 1), Bookmark::new(b, 2)]
        );
        assert_eq!(doc.storage_kind, Some(StorageKind::Ctb));
    }

    #[test]
    fn storage_kind_tokens_roundtrip() {
        for kind in [
            StorageKind::Ctb,
            StorageKind::Ctd,
            StorageKind::Ctx,
            StorageKind::Ctz,
            StorageKind::MultiFile,
        ] {
            assert_eq!(StorageKind::parse(kind.as_str()), Some(kind));
        }
        assert_eq!(StorageKind::parse("CTB"), None);
        assert_eq!(StorageKind::parse("multi-file"), None);
    }

    #[test]
    fn root_and_negative_queries_return_errors() {
        let mut tree = NodeTree::new();
        assert_eq!(tree.parent_of(NodeId::ROOT), Err(CoreError::RootNotMutable));
        assert_eq!(
            tree.sequence_of(NodeId::ROOT),
            Err(CoreError::RootNotMutable)
        );
        assert_eq!(
            tree.children_of(NodeId::new(7)),
            Err(CoreError::NodeNotFound(NodeId::new(7)))
        );
        assert_eq!(
            tree.parent_of(NodeId::new(-1)),
            Err(CoreError::InvalidNodeId(NodeId::new(-1)))
        );
        assert_eq!(
            tree.sequence_of(NodeId::new(-1)),
            Err(CoreError::InvalidNodeId(NodeId::new(-1)))
        );
        assert_eq!(
            tree.remove_subtree(NodeId::new(-1)),
            Err(CoreError::InvalidNodeId(NodeId::new(-1)))
        );
    }
}

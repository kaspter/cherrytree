//! Display-free tree node operations.
//!
//! This module owns the semantic write layer for the sidebar: every node
//! create / rename / delete / reorder / indent-outdent / drop / bookmark
//! operation is expressed as a [`TreeOp`] and applied through
//! [`apply_tree_op`]. The function mutates the core [`Document`] directly;
//! the GPUI view never touches the document on its own, it emits a
//! [`crate::tree::view::TreeAction`] that the shell (T9.5) routes here.
//!
//! Upstream references:
//! - `out/oracle-src/src/ct/ct_actions_tree.cc` (node add / rename / delete /
//!   move / indent / outdent / bookmark commands)
//! - `docs/rust/spec/core-model.md` §2.3/§2.4 (move index, cycle rules)
//! - `docs/rust/spec/tree-sidebar.md` §6.3 (drop rejection rules), §7.4
//!   (read-only rules)

use std::collections::{BTreeSet, HashSet};

use ct_core::{Bookmark, CoreError, Document, NodeContent, NodeData, NodeEntry, NodeId};
use thiserror::Error;

use super::dnd::{DndError, DropIntent, DropPosition, moving_roots, resolve_drop};

/// Static input to an operation. Reserved for policy that later waves may
/// inject (e.g. node-name prefixes); defaults match the upstream "New Node"
/// naming.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeOpContext {
    /// Base name for auto-created nodes; collisions are suffixed
    /// `"<prefix> 2"`, `"<prefix> 3"`, ...
    pub new_node_prefix: String,
}

impl Default for TreeOpContext {
    fn default() -> Self {
        Self {
            new_node_prefix: "New Node".to_string(),
        }
    }
}

/// A single tree write operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TreeOp {
    /// Append a new last child under `target`.
    AddChild { target: NodeId },
    /// Insert a new sibling immediately after `target`.
    AddSibling { target: NodeId },
    /// Rename an existing node.
    Rename { id: NodeId, name: String },
    /// Delete the given nodes (roots are de-duplicated before removal).
    Delete { ids: Vec<NodeId> },
    /// Swap the node with its previous sibling.
    MoveUp { id: NodeId },
    /// Swap the node with its next sibling.
    MoveDown { id: NodeId },
    /// Make the node the last child of its previous sibling.
    Indent { id: NodeId },
    /// Make the node the next sibling of its parent.
    Outdent { id: NodeId },
    /// Drop a selection onto `target` at the given position.
    Drop {
        source: Vec<NodeId>,
        target: NodeId,
        position: DropPosition,
        keep_focus: bool,
    },
    /// Flip the bookmark state of a node.
    ToggleBookmark { id: NodeId },
}

/// Structured failure of a tree operation. No variant panics; the core error
/// is mapped through [`TreeOpError::Core`].
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum TreeOpError {
    /// The node does not exist in the tree.
    #[error("node {0:?} not found")]
    NodeNotFound(NodeId),
    /// The node is read-only and this write action is refused.
    #[error("node {0:?} is read-only")]
    ReadOnly(NodeId),
    /// The node mirrors a shared master; renaming the shadow entry is refused
    /// conservatively (the master owns the displayed name).
    #[error("node {0:?} is a shared master reference; rename refused")]
    SharedMaster(NodeId),
    /// The supplied name is empty after trimming.
    #[error("node name must not be empty")]
    EmptyName,
    /// The node has no previous sibling to indent under.
    #[error("node has no previous sibling to indent under")]
    CannotIndent,
    /// The node's parent is the implicit root; it cannot outdent further.
    #[error("node's parent is the document root; cannot outdent")]
    CannotOutdent,
    /// The node already sits at the sibling boundary; the operation is a no-op.
    #[error("no-op: node is already at the sibling boundary")]
    NoOp,
    /// Drag-and-drop resolution rejected the gesture.
    #[error("drop rejected: {0}")]
    Dnd(#[from] DndError),
    /// A core-model invariant was violated.
    #[error("core model error: {0}")]
    Core(#[from] CoreError),
}

/// Outcome of a successful operation.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TreeOpResult {
    /// The newly created node id, when the operation created one.
    pub created: Option<NodeId>,
    /// Ids affected by the operation (created / renamed / moved / removed).
    pub affected: Vec<NodeId>,
    /// Suggested next cursor / selection node for the shell to restore.
    pub suggested_cursor: Option<NodeId>,
    /// New bookmark state, for [`TreeOp::ToggleBookmark`].
    pub bookmark_state: Option<bool>,
    /// Whether the drop should keep the previous selection / focus
    /// (upstream Shift-drag `keep_focus`).
    pub keep_focus: bool,
}

/// Apply `op` to `doc` under the given context.
///
/// The operation is atomic in the sense that validation (existence,
/// read-only, drop rules) runs before any mutation; a rejected op leaves the
/// document unchanged.
pub fn apply_tree_op(
    doc: &mut Document,
    op: &TreeOp,
    ctx: &TreeOpContext,
) -> Result<TreeOpResult, TreeOpError> {
    match op {
        TreeOp::AddChild { target } => add_child(doc, *target, ctx),
        TreeOp::AddSibling { target } => add_sibling(doc, *target, ctx),
        TreeOp::Rename { id, name } => rename(doc, *id, name),
        TreeOp::Delete { ids } => delete(doc, ids),
        TreeOp::MoveUp { id } => move_sibling(doc, *id, true),
        TreeOp::MoveDown { id } => move_sibling(doc, *id, false),
        TreeOp::Indent { id } => indent(doc, *id),
        TreeOp::Outdent { id } => outdent(doc, *id),
        TreeOp::Drop {
            source,
            target,
            position,
            keep_focus,
        } => drop(doc, source, *target, *position, *keep_focus),
        TreeOp::ToggleBookmark { id } => toggle_bookmark(doc, *id),
    }
}

fn entry(doc: &Document, id: NodeId) -> Result<&NodeEntry, TreeOpError> {
    doc.node(id).ok_or(TreeOpError::NodeNotFound(id))
}

fn require_writable(doc: &Document, id: NodeId) -> Result<(), TreeOpError> {
    let entry = entry(doc, id)?;
    if entry.data.is_readonly {
        return Err(TreeOpError::ReadOnly(id));
    }
    Ok(())
}

/// Compute a case-insensitively unique sibling name under `parent`.
fn unique_sibling_name(doc: &Document, parent: NodeId, base: &str) -> String {
    let existing: HashSet<String> = doc
        .tree
        .children_of(parent)
        .ok()
        .into_iter()
        .flatten()
        .filter_map(|sibling| doc.node(*sibling).map(|e| e.data.name.to_lowercase()))
        .collect();
    if !existing.contains(&base.to_lowercase()) {
        return base.to_string();
    }
    let mut suffix = 2;
    loop {
        let candidate = format!("{base} {suffix}");
        if !existing.contains(&candidate.to_lowercase()) {
            return candidate;
        }
        suffix += 1;
    }
}

fn add_child(
    doc: &mut Document,
    target: NodeId,
    ctx: &TreeOpContext,
) -> Result<TreeOpResult, TreeOpError> {
    require_writable(doc, target)?;
    let name = unique_sibling_name(doc, target, &ctx.new_node_prefix);
    let id = doc.create_node(target, NodeData::new(name), NodeContent::default())?;
    Ok(TreeOpResult {
        created: Some(id),
        affected: vec![id],
        suggested_cursor: Some(id),
        ..Default::default()
    })
}

fn add_sibling(
    doc: &mut Document,
    target: NodeId,
    ctx: &TreeOpContext,
) -> Result<TreeOpResult, TreeOpError> {
    require_writable(doc, target)?;
    let parent = doc.tree.parent_of(target)?;
    let siblings = doc.tree.children_of(parent)?;
    let index = siblings
        .iter()
        .position(|sibling| *sibling == target)
        .ok_or(TreeOpError::NodeNotFound(target))?;
    let name = unique_sibling_name(doc, parent, &ctx.new_node_prefix);
    let id = doc.tree.create_node_at(
        parent,
        index + 1,
        NodeData::new(name),
        NodeContent::default(),
    )?;
    Ok(TreeOpResult {
        created: Some(id),
        affected: vec![id],
        suggested_cursor: Some(id),
        ..Default::default()
    })
}

fn rename(doc: &mut Document, id: NodeId, name: &str) -> Result<TreeOpResult, TreeOpError> {
    require_writable(doc, id)?;
    let entry = entry(doc, id)?;
    if entry.shared_master_id.is_some() {
        return Err(TreeOpError::SharedMaster(id));
    }
    let trimmed = name.trim().to_string();
    if trimmed.is_empty() {
        return Err(TreeOpError::EmptyName);
    }
    if let Some(entry) = doc.node_mut(id) {
        entry.data.name = trimmed;
    }
    Ok(TreeOpResult {
        affected: vec![id],
        suggested_cursor: Some(id),
        ..Default::default()
    })
}

/// Crop the incoming ids to their selected roots, preserving tree order.
fn selected_roots(doc: &Document, ids: &[NodeId]) -> Vec<NodeId> {
    let set: BTreeSet<NodeId> = ids.iter().copied().collect();
    let mut roots: Vec<NodeId> = ids
        .iter()
        .copied()
        .filter(|id| {
            doc.tree
                .parent_of(*id)
                .map(|parent| !set.contains(&parent))
                .unwrap_or(true)
        })
        .collect();
    roots.sort();
    roots.dedup();
    // Keep preorder rather than raw id order when both differ.
    let preorder = doc.tree.preorder();
    roots.sort_by_key(|id| preorder.iter().position(|p| p == id).unwrap_or(usize::MAX));
    roots
}

fn delete(doc: &mut Document, ids: &[NodeId]) -> Result<TreeOpResult, TreeOpError> {
    let roots = selected_roots(doc, ids);
    if roots.is_empty() {
        return Ok(TreeOpResult::default());
    }
    for &root in &roots {
        require_writable(doc, root)?;
    }

    // Suggested cursor before mutating: first root's next surviving sibling,
    // otherwise its previous sibling, otherwise its parent.
    let suggested = suggest_delete_cursor(doc, &roots);

    let mut removed = Vec::new();
    for &root in &roots {
        let mut these = doc.tree.remove_subtree(root)?;
        removed.append(&mut these);
    }

    // Drop bookmarks that referenced deleted nodes.
    doc.bookmarks
        .retain(|bookmark| !removed.contains(&bookmark.node_id));

    Ok(TreeOpResult {
        affected: removed,
        suggested_cursor: suggested,
        ..Default::default()
    })
}

fn suggest_delete_cursor(doc: &Document, roots: &[NodeId]) -> Option<NodeId> {
    let first = *roots.first()?;
    let parent = doc.tree.parent_of(first).ok()?;
    let siblings = doc.tree.children_of(parent).ok()?;
    let position = siblings.iter().position(|s| *s == first)?;
    let after = siblings.iter().skip(position + 1).copied().next();
    let before = siblings.iter().take(position).copied().next_back();
    after
        .or(before)
        .filter(|id| !roots.contains(id))
        .or(if parent.is_root() { None } else { Some(parent) })
}

fn move_sibling(doc: &mut Document, id: NodeId, up: bool) -> Result<TreeOpResult, TreeOpError> {
    require_writable(doc, id)?;
    let parent = doc.tree.parent_of(id)?;
    let siblings = doc.tree.children_of(parent)?;
    let index = siblings
        .iter()
        .position(|sibling| *sibling == id)
        .ok_or(TreeOpError::NodeNotFound(id))?;

    let destination = if up {
        index.checked_sub(1)
    } else {
        index.checked_add(1).filter(|&i| i < siblings.len())
    };
    let Some(destination) = destination else {
        return Ok(TreeOpResult {
            affected: vec![id],
            suggested_cursor: Some(id),
            ..Default::default()
        });
    };

    doc.tree.move_node(id, parent, destination)?;
    Ok(TreeOpResult {
        affected: vec![id],
        suggested_cursor: Some(id),
        ..Default::default()
    })
}

fn indent(doc: &mut Document, id: NodeId) -> Result<TreeOpResult, TreeOpError> {
    require_writable(doc, id)?;
    let parent = doc.tree.parent_of(id)?;
    let siblings = doc.tree.children_of(parent)?;
    let index = siblings
        .iter()
        .position(|sibling| *sibling == id)
        .ok_or(TreeOpError::NodeNotFound(id))?;
    if index == 0 {
        return Err(TreeOpError::CannotIndent);
    }
    let previous = siblings[index - 1];
    require_writable(doc, previous)?;
    let child_count = doc.tree.children_of(previous)?.len();
    doc.tree.move_node(id, previous, child_count)?;
    Ok(TreeOpResult {
        affected: vec![id],
        suggested_cursor: Some(id),
        ..Default::default()
    })
}

fn outdent(doc: &mut Document, id: NodeId) -> Result<TreeOpResult, TreeOpError> {
    require_writable(doc, id)?;
    let parent = doc.tree.parent_of(id)?;
    if parent.is_root() {
        return Err(TreeOpError::CannotOutdent);
    }
    require_writable(doc, parent)?;
    let grandparent = doc.tree.parent_of(parent)?;
    let parent_siblings = doc.tree.children_of(grandparent)?;
    let parent_index = parent_siblings
        .iter()
        .position(|sibling| *sibling == parent)
        .ok_or(TreeOpError::NodeNotFound(parent))?;
    doc.tree.move_node(id, grandparent, parent_index + 1)?;
    Ok(TreeOpResult {
        affected: vec![id],
        suggested_cursor: Some(id),
        ..Default::default()
    })
}

fn drop(
    doc: &mut Document,
    source: &[NodeId],
    target: NodeId,
    position: DropPosition,
    keep_focus: bool,
) -> Result<TreeOpResult, TreeOpError> {
    let source_set: BTreeSet<NodeId> = source.iter().copied().collect();
    let roots = moving_roots(doc, &source_set);
    if roots.is_empty() {
        return Err(DndError::MovingEmpty.into());
    }
    for &root in &roots {
        require_writable(doc, root)?;
    }
    require_writable(doc, target)?;

    let intent = DropIntent { target, position };
    let resolved = resolve_drop(doc, &roots, &intent, keep_focus)?;

    for (offset, &root) in roots.iter().enumerate() {
        doc.tree
            .move_node(root, resolved.new_parent, resolved.index + offset)?;
    }

    let suggested_cursor = roots.first().copied();
    Ok(TreeOpResult {
        affected: roots,
        suggested_cursor,
        keep_focus,
        ..Default::default()
    })
}

fn toggle_bookmark(doc: &mut Document, id: NodeId) -> Result<TreeOpResult, TreeOpError> {
    entry(doc, id)?;
    let bookmarked = doc.bookmarks.iter().any(|bookmark| bookmark.node_id == id);
    let state = if bookmarked {
        doc.bookmarks.retain(|bookmark| bookmark.node_id != id);
        false
    } else {
        let sequence = doc
            .bookmarks
            .iter()
            .map(|bookmark| bookmark.sequence)
            .max()
            .unwrap_or(0)
            .saturating_add(1);
        doc.bookmarks.push(Bookmark::new(id, sequence));
        true
    };
    Ok(TreeOpResult {
        affected: vec![id],
        suggested_cursor: Some(id),
        bookmark_state: Some(state),
        ..Default::default()
    })
}

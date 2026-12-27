//! Tree projection over a read-only [`Document`].
//!
//! Pure, display-free derivation of the visible row list from the node tree,
//! the expanded set and the icon configuration. The model never mutates the
//! document; shared nodes resolve through their master entry, falling back to
//! the shadow entry when the master is absent (OBS-2).
//!
//! Upstream references:
//! - `out/oracle-src/src/ct/ct_treestore.h:59-80` (`CtTreeModelColumns`)
//! - `docs/rust/spec/core-model.md` §2.2 (shared master resolution)

use std::collections::HashSet;

use ct_core::{Document, NodeEntry, NodeId, Rgb24};

use super::icons::{TreeIconConfig, aux_icon, primary_icon};

/// One visible row in the sidebar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// Target node id.
    pub id: NodeId,
    /// Parent node id (top-level nodes report [`NodeId::ROOT`]).
    pub parent: NodeId,
    /// Depth in the tree; root children start at 0.
    pub depth: usize,
    /// Whether the node has children.
    pub has_children: bool,
    /// Whether the node is expanded in the current projection.
    pub expanded: bool,
    /// Display name (resolved through the shared master when applicable).
    pub name: String,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strikethrough: bool,
    /// Explicit foreground; `None` falls back to the shell default foreground.
    pub foreground: Option<Rgb24>,
    /// Resolved primary stock icon name.
    pub primary_icon: &'static str,
    /// Resolved auxiliary stock icon name, if any.
    pub aux_icon: Option<&'static str>,
    pub is_readonly: bool,
    pub is_bookmarked: bool,
    pub excluded_from_search: bool,
}

/// Data holder for a node: shared nodes fold onto their resolved master so
/// selection output can de-duplicate mirror rows.
#[must_use]
pub fn data_holder(doc: &Document, id: NodeId) -> NodeId {
    match doc.node(id).and_then(|entry| entry.shared_master_id) {
        Some(master) if doc.node(master).is_some() => master,
        _ => id,
    }
}

/// Resolve the effective entry for a node: shared nodes resolve through their
/// master; a missing master falls back to the shadow entry (the headless
/// equivalent of the upstream warning log).
fn resolved(doc: &Document, id: NodeId) -> Option<&NodeEntry> {
    let entry = doc.node(id)?;
    match entry.shared_master_id {
        Some(master) => Some(doc.node(master).unwrap_or(entry)),
        None => Some(entry),
    }
}

/// Collect the bookmarked node ids of the document.
fn bookmark_set(doc: &Document) -> HashSet<NodeId> {
    doc.bookmarks
        .iter()
        .map(|bookmark| bookmark.node_id)
        .collect()
}

/// Derive the visible row list in depth-first preorder.
///
/// A node is visible iff every ancestor is in `expanded`; collapsed nodes stay
/// visible themselves but their subtree is skipped.
pub fn visible_rows(doc: &Document, expanded: &HashSet<NodeId>, cfg: &TreeIconConfig) -> Vec<Row> {
    let bookmarks = bookmark_set(doc);
    let mut rows = Vec::with_capacity(doc.tree.len());
    walk(doc, NodeId::ROOT, 0, expanded, &bookmarks, cfg, &mut rows);
    rows
}

fn walk(
    doc: &Document,
    parent: NodeId,
    depth: usize,
    expanded: &HashSet<NodeId>,
    bookmarks: &HashSet<NodeId>,
    cfg: &TreeIconConfig,
    rows: &mut Vec<Row>,
) {
    let Ok(children) = doc.tree.children_of(parent) else {
        return;
    };
    for &child in children {
        let Some(entry) = resolved(doc, child) else {
            continue;
        };
        let has_children = doc
            .tree
            .children_of(child)
            .map(|kids| !kids.is_empty())
            .unwrap_or(false);
        let is_open = expanded.contains(&child);
        let excluded = entry.data.exclude_me_from_search || entry.data.exclude_children_from_search;

        rows.push(Row {
            id: child,
            parent,
            depth,
            has_children,
            expanded: is_open,
            name: entry.data.name.clone(),
            bold: entry.data.is_bold,
            italic: entry.data.is_italic,
            underline: entry.data.is_underline,
            strikethrough: entry.data.is_strikethrough,
            foreground: entry.data.foreground_rgb24,
            primary_icon: primary_icon(depth, &entry.data.syntax, entry.data.custom_icon_id, cfg),
            aux_icon: aux_icon(
                entry.data.is_readonly,
                bookmarks.contains(&child),
                excluded,
                cfg.aux_icon_hide,
            ),
            is_readonly: entry.data.is_readonly,
            is_bookmarked: bookmarks.contains(&child),
            excluded_from_search: excluded,
        });

        if has_children && is_open {
            walk(doc, child, depth + 1, expanded, bookmarks, cfg, rows);
        }
    }
}

/// Ancestor chain from the root to `id`, inclusive of `id` (excluding the
/// implicit root). Used by `reveal_and_select` to expand the path.
pub fn ancestor_chain(doc: &Document, id: NodeId) -> Vec<NodeId> {
    let mut chain = Vec::new();
    let mut cursor = match doc.tree.parent_of(id) {
        Ok(parent) => parent,
        Err(_) => return chain,
    };
    while !cursor.is_root() {
        chain.push(cursor);
        cursor = match doc.tree.parent_of(cursor) {
            Ok(parent) => parent,
            Err(_) => break,
        };
    }
    chain.reverse();
    chain.push(id);
    chain
}

/// Count direct and total descendants of `id` (status bar / tree info helper).
pub fn descendant_counts(doc: &Document, id: NodeId) -> (usize, usize) {
    let direct = doc.tree.children_of(id).map(|kids| kids.len()).unwrap_or(0);
    let mut total = 0usize;
    let mut stack: Vec<NodeId> = doc
        .tree
        .children_of(id)
        .map(|kids| kids.to_vec())
        .unwrap_or_default();
    while let Some(current) = stack.pop() {
        total += 1;
        if let Ok(kids) = doc.tree.children_of(current) {
            stack.extend(kids.iter());
        }
    }
    (direct, total)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ct_core::{NodeContent, NodeData};

    fn doc_with_tree() -> Document {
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
        let _d = doc
            .create_node(c, NodeData::new("D"), NodeContent::from_plain_text("d"))
            .unwrap();
        doc.bookmarks.push(ct_core::Bookmark::new(b, 1));
        doc
    }

    #[test]
    fn collapsed_tree_shows_top_level_only() {
        let doc = doc_with_tree();
        let rows = visible_rows(&doc, &HashSet::new(), &TreeIconConfig::default());
        let names: Vec<_> = rows.iter().map(|row| row.name.clone()).collect();
        assert_eq!(names, vec!["A", "B"]);
        assert!(rows[0].has_children);
        assert!(!rows[1].has_children);
    }

    #[test]
    fn expanded_tree_includes_preorder_descendants() {
        let doc = doc_with_tree();
        let expanded: HashSet<_> = [NodeId::new(1), NodeId::new(3)].into_iter().collect();
        let rows = visible_rows(&doc, &expanded, &TreeIconConfig::default());
        let names: Vec<_> = rows.iter().map(|row| row.name.clone()).collect();
        assert_eq!(names, vec!["A", "C", "D", "B"]);
        assert_eq!(rows[1].depth, 1);
        assert_eq!(rows[2].depth, 2);
    }

    #[test]
    fn shared_node_resolves_through_master() {
        let mut doc = doc_with_tree();
        let master = NodeId::new(1);
        let shadow = NodeId::new(2);
        doc.node_mut(shadow).unwrap().shared_master_id = Some(master);
        doc.node_mut(master).unwrap().data.name = "Master".to_string();
        let rows = visible_rows(&doc, &HashSet::new(), &TreeIconConfig::default());
        let shadow_row = rows.iter().find(|row| row.id == shadow).unwrap();
        assert_eq!(shadow_row.name, "Master");
    }

    #[test]
    fn bookmark_and_excluded_flags_are_projected() {
        let mut doc = doc_with_tree();
        doc.node_mut(NodeId::new(2)).unwrap().data.is_readonly = true;
        doc.node_mut(NodeId::new(2))
            .unwrap()
            .data
            .exclude_me_from_search = true;
        let rows = visible_rows(&doc, &HashSet::new(), &TreeIconConfig::default());
        let b = rows.iter().find(|row| row.id == NodeId::new(2)).unwrap();
        assert!(b.is_bookmarked);
        assert!(b.is_readonly);
        assert!(b.excluded_from_search);
        // ro + bookmark + excl → ct_ghostlockpin (spec §5.2 table).
        assert_eq!(b.aux_icon, Some("ct_ghostlockpin"));
    }

    #[test]
    fn ancestor_chain_runs_root_to_target() {
        let doc = doc_with_tree();
        let chain = ancestor_chain(&doc, NodeId::new(4));
        assert_eq!(chain, vec![NodeId::new(1), NodeId::new(3), NodeId::new(4)]);
    }

    #[test]
    fn descendant_counts_direct_and_total() {
        let doc = doc_with_tree();
        assert_eq!(descendant_counts(&doc, NodeId::new(1)), (1, 2));
        assert_eq!(descendant_counts(&doc, NodeId::new(2)), (0, 0));
    }
}

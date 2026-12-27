//! Drag-and-drop drop resolution and validation.
//!
//! Pure logic: the GPUI gesture layer supplies a [`DropIntent`] (target row +
//! position); this module resolves the destination parent and sibling index,
//! and rejects invalid drops upstream-style. The actual `NodeTree::move_node`
//! call is a write path deferred to M5 (spec OBS-1); this module never mutates
//! the document.
//!
//! Upstream references:
//! - `out/oracle-src/src/ct/ct_main_win_multi_node_events.cc:417-470`
//!   (`_move_tree_nodes_on_drop`)
//! - `out/oracle-src/src/ct/ct_main_win_events.cc:705-760` (drop positions)
//! - `docs/rust/spec/core-model.md` §2.3/§2.4 (move index, cycle error)

use std::collections::BTreeSet;

use ct_core::{Document, NodeId};

/// Drop position relative to the target row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DropPosition {
    /// Before the target sibling.
    Before,
    /// After the target sibling.
    After,
    /// Inside the target (append as last child).
    Into,
}

/// A pending drop gesture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DropIntent {
    /// Target row id.
    pub target: NodeId,
    /// Where the drop landed relative to the target.
    pub position: DropPosition,
}

/// Rejected drop reason.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum DndError {
    /// No nodes are being dragged.
    #[error("no moving nodes")]
    MovingEmpty,
    /// The drop target is itself in the moving set.
    #[error("drop target is being moved")]
    TargetInMoveSet,
    /// The destination parent is a descendant of a moving node (cycle).
    #[error("drop would create a cycle")]
    Cycle,
    /// A multi-selection spans more than one parent.
    #[error("selected nodes must share one parent")]
    CrossParent,
    /// The target node does not exist.
    #[error("target node not found")]
    TargetNotFound,
}

/// Resolved destination ready for a later `NodeTree::move_node` call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResolvedDrop {
    /// Destination parent id (root allowed for top-level reparenting).
    pub new_parent: NodeId,
    /// Sibling index in the destination list after the moving nodes detach.
    pub index: usize,
    /// Shift held: keep the focus/selection after the move (upstream
    /// `keep_focus`).
    pub keep_focus: bool,
}

/// Crop the moving set to its roots: moving nodes whose parent is not moving.
pub fn moving_roots(doc: &Document, moving: &BTreeSet<NodeId>) -> Vec<NodeId> {
    moving
        .iter()
        .copied()
        .filter(|id| {
            doc.tree
                .parent_of(*id)
                .map(|parent| !moving.contains(&parent))
                .unwrap_or(true)
        })
        .collect()
}

/// Validate and resolve a drop.
pub fn resolve_drop(
    doc: &Document,
    moving: &[NodeId],
    intent: &DropIntent,
    keep_focus: bool,
) -> Result<ResolvedDrop, DndError> {
    if moving.is_empty() {
        return Err(DndError::MovingEmpty);
    }
    let moving_set: BTreeSet<NodeId> = moving.iter().copied().collect();
    if moving_set.contains(&intent.target) {
        return Err(DndError::TargetInMoveSet);
    }

    let roots = moving_roots(doc, &moving_set);
    let parents: Vec<NodeId> = roots
        .iter()
        .filter_map(|root| doc.tree.parent_of(*root).ok())
        .collect();
    if roots.len() > 1 && parents.iter().any(|parent| *parent != parents[0]) {
        return Err(DndError::CrossParent);
    }

    let new_parent = match intent.position {
        DropPosition::Into => intent.target,
        DropPosition::Before | DropPosition::After => doc
            .tree
            .parent_of(intent.target)
            .map_err(|_| DndError::TargetNotFound)?,
    };

    // Cycle: walking the new parent's ancestors, any moving root on the chain
    // means the new parent is its descendant.
    let mut cursor = new_parent;
    while !cursor.is_root() {
        if moving_set.contains(&cursor) {
            return Err(DndError::Cycle);
        }
        cursor = doc
            .tree
            .parent_of(cursor)
            .map_err(|_| DndError::TargetNotFound)?;
    }

    let siblings = doc
        .tree
        .children_of(new_parent)
        .map_err(|_| DndError::TargetNotFound)?;
    let index = match intent.position {
        DropPosition::Into => siblings.len(),
        DropPosition::Before | DropPosition::After => {
            let target_ix = siblings
                .iter()
                .position(|sibling| *sibling == intent.target)
                .ok_or(DndError::TargetNotFound)?;
            let siblings_before = siblings[..target_ix]
                .iter()
                .filter(|sibling| !moving_set.contains(*sibling))
                .count();
            match intent.position {
                DropPosition::Before => siblings_before,
                DropPosition::After => siblings_before + 1,
                DropPosition::Into => unreachable!(),
            }
        }
    };

    Ok(ResolvedDrop {
        new_parent,
        index,
        keep_focus,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ct_core::{NodeContent, NodeData};

    /// Tree: root → A(1) → C(3) → D(4); root → B(2).
    fn doc() -> Document {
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
        let _ = b;
        doc
    }

    #[test]
    fn reject_target_in_move_set() {
        let doc = doc();
        let intent = DropIntent {
            target: NodeId::new(1),
            position: DropPosition::After,
        };
        assert_eq!(
            resolve_drop(&doc, &[NodeId::new(1)], &intent, false),
            Err(DndError::TargetInMoveSet)
        );
    }

    #[test]
    fn reject_cycle_when_dropping_under_descendant() {
        let doc = doc();
        // Move A under its own child C.
        let intent = DropIntent {
            target: NodeId::new(3),
            position: DropPosition::Into,
        };
        assert_eq!(
            resolve_drop(&doc, &[NodeId::new(1)], &intent, false),
            Err(DndError::Cycle)
        );
    }

    #[test]
    fn reject_cross_parent_selection() {
        let doc = doc();
        let intent = DropIntent {
            target: NodeId::new(1),
            position: DropPosition::After,
        };
        // C(3) lives under A(1), B(2) lives under root; the moving roots span
        // two parents, and the target A(1) is outside the moving set →
        // cross-parent rejection fires before any cycle check.
        assert_eq!(
            resolve_drop(&doc, &[NodeId::new(3), NodeId::new(2)], &intent, false),
            Err(DndError::CrossParent)
        );
    }

    #[test]
    fn resolve_into_appends_child() {
        let doc = doc();
        let intent = DropIntent {
            target: NodeId::new(2),
            position: DropPosition::Into,
        };
        let resolved = resolve_drop(&doc, &[NodeId::new(4)], &intent, true).unwrap();
        assert_eq!(resolved.new_parent, NodeId::new(2));
        assert_eq!(resolved.index, 0);
        assert!(resolved.keep_focus);
    }

    #[test]
    fn resolve_before_after_skips_moving_predecessors() {
        let doc = doc();
        // Move D(4) after B(2) at root level.
        let intent = DropIntent {
            target: NodeId::new(2),
            position: DropPosition::After,
        };
        let resolved = resolve_drop(&doc, &[NodeId::new(4)], &intent, false).unwrap();
        assert_eq!(resolved.new_parent, NodeId::ROOT);
        assert_eq!(resolved.index, 2);

        let before = DropIntent {
            target: NodeId::new(2),
            position: DropPosition::Before,
        };
        let resolved = resolve_drop(&doc, &[NodeId::new(4)], &before, false).unwrap();
        assert_eq!(resolved.index, 1);
    }

    #[test]
    fn roots_crop_excludes_moving_ancestors() {
        let doc = doc();
        let moving: BTreeSet<_> = [NodeId::new(1), NodeId::new(3), NodeId::new(4)]
            .into_iter()
            .collect();
        assert_eq!(moving_roots(&doc, &moving), vec![NodeId::new(1)]);
    }
}

//! Tree selection model.
//!
//! Four concepts are kept separate, matching upstream `MULTI_NODE_EDITOR.md`:
//! the active editor node (supplied by the shell/editor layer, M4 defaults to
//! the cursor), the tree cursor, the full selected set, and the selected
//! roots. This module owns the cursor, anchor and selected set; range order
//! is supplied by the caller (visible-row preorder).
//!
//! Upstream references:
//! - `out/oracle-src/MULTI_NODE_EDITOR.md` (Selection Flow, Targeting Model)
//! - `out/oracle-src/src/ct/ct_main_win.h:160-169` (cursor/selected accessors)

use std::collections::BTreeSet;

use ct_core::{Document, NodeId};

use super::model::data_holder;

/// Selection state for one tree sidebar.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SelectionModel {
    cursor: Option<NodeId>,
    anchor: Option<NodeId>,
    selected: BTreeSet<NodeId>,
}

impl SelectionModel {
    /// Empty selection.
    pub fn new() -> Self {
        Self::default()
    }

    /// Current tree cursor.
    pub fn cursor_node(&self) -> Option<NodeId> {
        self.cursor
    }

    /// Range anchor (last Shift-click endpoint).
    pub fn anchor(&self) -> Option<NodeId> {
        self.anchor
    }

    /// Full selected set, in id order (callers re-order by tree preorder).
    pub fn selected(&self) -> &BTreeSet<NodeId> {
        &self.selected
    }

    /// Whether `id` is selected.
    pub fn is_selected(&self, id: NodeId) -> bool {
        self.selected.contains(&id)
    }

    /// Handle a row activation.
    ///
    /// - `additive` (Ctrl/Cmd): toggle the row; cursor and anchor follow it.
    /// - `extend` (Shift): select the range between the anchor and the row;
    ///   cursor follows the row.
    /// - plain: single-select the row.
    ///
    /// `order` is the visible-row preorder used for range computation.
    pub fn click(&mut self, id: NodeId, additive: bool, extend: bool, order: &[NodeId]) {
        if additive {
            if self.selected.remove(&id) {
                // toggled off; cursor/anchor still follow the toggled row.
            } else {
                self.selected.insert(id);
            }
            self.cursor = Some(id);
            self.anchor = Some(id);
            return;
        }

        if extend {
            let anchor = self.anchor.or(self.cursor).unwrap_or(id);
            let range = range_between(order, anchor, id);
            self.selected = range.into_iter().collect();
            self.cursor = Some(id);
            self.anchor = Some(anchor);
            return;
        }

        self.selected = BTreeSet::from([id]);
        self.cursor = Some(id);
        self.anchor = Some(id);
    }

    /// Replace the selection with a single node (programmatic reveal/select).
    pub fn set_single(&mut self, id: NodeId) {
        self.selected = BTreeSet::from([id]);
        self.cursor = Some(id);
        self.anchor = Some(id);
    }

    /// Move the cursor by `delta` rows in `order`; plain move replaces the
    /// selection, `extend` keeps the range anchored (Shift+Up/Down).
    pub fn move_cursor(&mut self, order: &[NodeId], delta: isize, extend: bool) {
        if order.is_empty() {
            return;
        }
        let current = self.cursor.unwrap_or(order[0]);
        let current_ix = order.iter().position(|id| *id == current).unwrap_or(0);
        let next = (current_ix as isize + delta).clamp(0, order.len() as isize - 1) as usize;
        let id = order[next];
        if extend {
            let anchor = self.anchor.or(self.cursor).unwrap_or(id);
            self.selected = range_between(order, anchor, id).into_iter().collect();
            self.cursor = Some(id);
            self.anchor = Some(anchor);
        } else {
            self.set_single(id);
        }
    }

    /// Selected ids in `order` (visible-row preorder).
    pub fn selected_nodes(&self, order: &[NodeId]) -> Vec<NodeId> {
        order
            .iter()
            .copied()
            .filter(|id| self.selected.contains(id))
            .collect()
    }

    /// Selected ids in `order` folded by data holder (shared master).
    ///
    /// Multiple selected rows resolving to the same data holder collapse to
    /// the first one in tree/visible order (spec §7.1).
    pub fn selected_nodes_dedup(&self, doc: &Document, order: &[NodeId]) -> Vec<NodeId> {
        let mut seen = BTreeSet::new();
        order
            .iter()
            .copied()
            .filter(|id| self.selected.contains(id))
            .filter(|id| seen.insert(data_holder(doc, *id)))
            .collect()
    }

    /// Selected roots: selected nodes whose parent is not also selected,
    /// folded by data holder.
    pub fn roots(&self, doc: &Document) -> Vec<NodeId> {
        let mut seen = BTreeSet::new();
        self.selected
            .iter()
            .copied()
            .filter(|id| {
                doc.tree
                    .parent_of(*id)
                    .map(|parent| !self.selected.contains(&parent))
                    .unwrap_or(true)
            })
            .filter(|id| seen.insert(data_holder(doc, *id)))
            .collect()
    }

    /// Clear the whole selection.
    pub fn clear(&mut self) {
        self.selected.clear();
        self.cursor = None;
        self.anchor = None;
    }
}

/// Inclusive id range between two endpoints in `order`; endpoints absent from
/// `order` collapse to the available endpoint.
fn range_between(order: &[NodeId], from: NodeId, to: NodeId) -> Vec<NodeId> {
    let Some(from_ix) = order.iter().position(|id| *id == from) else {
        return vec![to];
    };
    let Some(to_ix) = order.iter().position(|id| *id == to) else {
        return vec![from];
    };
    let (lo, hi) = if from_ix <= to_ix {
        (from_ix, to_ix)
    } else {
        (to_ix, from_ix)
    };
    order[lo..=hi].to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ct_core::{NodeContent, NodeData};

    fn order() -> Vec<NodeId> {
        vec![1, 2, 3, 4, 5].into_iter().map(NodeId::new).collect()
    }

    #[test]
    fn plain_click_single_selects() {
        let mut sel = SelectionModel::new();
        sel.click(NodeId::new(3), false, false, &order());
        assert_eq!(sel.selected_nodes(&order()), vec![NodeId::new(3)]);
        assert_eq!(sel.cursor_node(), Some(NodeId::new(3)));
    }

    #[test]
    fn ctrl_adds_and_toggles_off() {
        let mut sel = SelectionModel::new();
        sel.click(NodeId::new(1), true, false, &order());
        sel.click(NodeId::new(3), true, false, &order());
        assert_eq!(
            sel.selected_nodes(&order()),
            vec![NodeId::new(1), NodeId::new(3)]
        );
        sel.click(NodeId::new(1), true, false, &order());
        assert_eq!(sel.selected_nodes(&order()), vec![NodeId::new(3)]);
    }

    #[test]
    fn shift_selects_inclusive_range() {
        let mut sel = SelectionModel::new();
        sel.click(NodeId::new(1), false, false, &order());
        sel.click(NodeId::new(4), false, true, &order());
        assert_eq!(
            sel.selected_nodes(&order()),
            vec![1, 2, 3, 4]
                .into_iter()
                .map(NodeId::new)
                .collect::<Vec<_>>()
        );
        assert_eq!(sel.cursor_node(), Some(NodeId::new(4)));
        assert_eq!(sel.anchor(), Some(NodeId::new(1)));
    }

    #[test]
    fn shift_backward_range_still_inclusive() {
        let mut sel = SelectionModel::new();
        sel.click(NodeId::new(5), false, false, &order());
        sel.click(NodeId::new(2), false, true, &order());
        assert_eq!(
            sel.selected_nodes(&order()),
            vec![2, 3, 4, 5]
                .into_iter()
                .map(NodeId::new)
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn roots_exclude_selected_ancestors() {
        let mut doc = Document::new();
        let a = doc
            .create_node(
                NodeId::ROOT,
                NodeData::new("A"),
                NodeContent::from_plain_text("a"),
            )
            .unwrap();
        let b = doc
            .create_node(a, NodeData::new("B"), NodeContent::from_plain_text("b"))
            .unwrap();
        let mut sel = SelectionModel::new();
        sel.click(a, false, false, &[a, b]);
        sel.click(b, true, false, &[a, b]);
        assert_eq!(sel.roots(&doc), vec![a]);
    }

    #[test]
    fn shared_master_selection_dedups_to_first_row() {
        let mut doc = Document::new();
        let master = doc
            .create_node(
                NodeId::ROOT,
                NodeData::new("M"),
                NodeContent::from_plain_text("m"),
            )
            .unwrap();
        let shadow = doc
            .create_node(
                NodeId::ROOT,
                NodeData::new("S"),
                NodeContent::from_plain_text("s"),
            )
            .unwrap();
        doc.node_mut(shadow).unwrap().shared_master_id = Some(master);
        let mut sel = SelectionModel::new();
        sel.click(master, false, false, &[master, shadow]);
        sel.click(shadow, true, false, &[master, shadow]);
        assert_eq!(
            sel.selected_nodes_dedup(&doc, &[master, shadow]),
            vec![master]
        );
        assert_eq!(
            sel.selected_nodes_dedup(&doc, &[shadow, master]),
            vec![shadow]
        );
        assert_eq!(sel.roots(&doc), vec![master]);
    }

    #[test]
    fn cursor_move_wraps_clamps() {
        let mut sel = SelectionModel::new();
        sel.click(NodeId::new(1), false, false, &order());
        sel.move_cursor(&order(), -1, false);
        assert_eq!(sel.cursor_node(), Some(NodeId::new(1)));
        sel.move_cursor(&order(), 3, false);
        assert_eq!(sel.cursor_node(), Some(NodeId::new(4)));
        sel.move_cursor(&order(), 10, false);
        assert_eq!(sel.cursor_node(), Some(NodeId::new(5)));
    }
}

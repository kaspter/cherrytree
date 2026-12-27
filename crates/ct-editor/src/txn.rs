//! Editor transaction / undo-redo controller (spec `editor-transactions.md` v1.0).
//!
//! Per-node independent undo/redo stacks, action grouping (`Typing`/`Deleting`/`Atomic`),
//! non-recorded programmatic slots, savepoint-based dirty tracking and capacity trimming.
//!
//! The controller keeps only inverse-transaction metadata; the rich [`Document`] content
//! itself lives in the editor layer, matching the view-layer History split frozen in
//! spec §6.1. Core never sees the History types: this module owns every undo/redo state.

use std::collections::BTreeMap;
use std::time::Duration;

use ct_core::NodeId;
use gpui_rich::model::block::Document;
use gpui_rich::model::selection::DocumentSelection;
use gpui_rich::model::transaction::{
    AppliedTransaction, ChangeSet, HistoryInstant, HistoryMergeGroup, Transaction,
};

/// Default undo/redo entry capacity, mapped to `limit_undoable_steps`
/// (upstream `ct_config.h:277`; spec §6.2).
pub const DEFAULT_CAPACITY: usize = 10;
const MIN_CAPACITY: usize = 1;
const MAX_CAPACITY: usize = 10_000;
/// Coalescing window, aligned with gpui-rich `DEFAULT_COALESCE_WINDOW` (500 ms).
const COALESCE_WINDOW: Duration = Duration::from_millis(500);

/// Opaque document-level savepoint token (spec §7: `is_dirty_since` is the sole
/// dirty-query source; the controller keeps no separate dirty boolean).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Savepoint {
    states: BTreeMap<NodeId, u64>,
}

/// One reversible entry on the undo stack.
struct UndoEntry {
    inverse: Transaction,
    group: HistoryMergeGroup,
    timestamp: HistoryInstant,
    state_before: u64,
    state_after: u64,
    selection_after: Option<DocumentSelection>,
}

/// One forward entry on the redo stack.
struct RedoEntry {
    transaction: Transaction,
    state_before: u64,
    state_after: u64,
}

/// Per-node undo/redo history (spec §2.1: each node keeps an independent stack).
struct NodeHistory {
    undo: Vec<UndoEntry>,
    redo: Vec<RedoEntry>,
    current_state: u64,
    next_state: u64,
    coalescing_broken: bool,
    saved_state: u64,
    recordable: bool,
}

impl Default for NodeHistory {
    fn default() -> Self {
        Self {
            undo: Vec::new(),
            redo: Vec::new(),
            current_state: 0,
            next_state: 1,
            coalescing_broken: false,
            saved_state: 0,
            recordable: true,
        }
    }
}

/// Editor transaction controller: the only entry point into undo/redo for this crate
/// (spec §6.1: commands must not bypass the controller to touch a view History).
pub struct TxnController {
    nodes: BTreeMap<NodeId, NodeHistory>,
    active: Option<NodeId>,
    capacity: usize,
    programmatic_depth: usize,
}

impl Default for TxnController {
    fn default() -> Self {
        Self::with_defaults()
    }
}

impl TxnController {
    /// Build a controller with the default capacity (10, spec §6.2).
    #[must_use]
    pub fn with_defaults() -> Self {
        Self::new(DEFAULT_CAPACITY)
    }

    /// Build a controller with an explicit capacity; the value is clamped to
    /// `1..=10_000` (config range, spec §6.2).
    #[must_use]
    pub fn new(capacity: usize) -> Self {
        Self {
            nodes: BTreeMap::new(),
            active: None,
            capacity: capacity.clamp(MIN_CAPACITY, MAX_CAPACITY),
            programmatic_depth: 0,
        }
    }

    /// Configured undo/redo capacity.
    #[must_use]
    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// Currently edited node, if any.
    #[must_use]
    pub fn active_node(&self) -> Option<NodeId> {
        self.active
    }

    // ------------------------------------------------------------------
    // Node lifecycle (spec §5.3)
    // ------------------------------------------------------------------

    /// Switch to a node. Its history is lazily created and retained across switches;
    /// switching back restores the original stack without polluting other nodes.
    pub fn on_node_switched(&mut self, node: NodeId) {
        self.nodes.entry(node).or_default();
        self.active = Some(node);
    }

    /// Release a node's whole history. Other nodes' stacks are untouched.
    pub fn on_node_removed(&mut self, node: NodeId) {
        self.nodes.remove(&node);
        if self.active == Some(node) {
            self.active = None;
        }
    }

    /// Mark whether a node participates in this History (spec §5.3 / T5.2-14:
    /// non-rich-text nodes are never recorded here; the exact plain/code-box
    /// strategy is refined with T5.6).
    pub fn set_node_recordable(&mut self, node: NodeId, recordable: bool) {
        self.nodes.entry(node).or_default().recordable = recordable;
    }

    // ------------------------------------------------------------------
    // Non-recorded programmatic slot (spec §5.1, §2.5)
    // ------------------------------------------------------------------

    /// Enter a non-recorded programmatic slot (bulk paste, bulk indentation,
    /// snapshot restore, bridge rebuild). Entries recorded inside the slot are
    /// suppressed and no dirty state is marked while the slot is open.
    pub fn begin_programmatic(&mut self) {
        self.programmatic_depth += 1;
    }

    /// Leave the current programmatic slot. `dirty` reports whether the batch
    /// changed content; when it does, the document ends up dirty without any
    /// undo entry being pushed.
    pub fn end_programmatic(&mut self, dirty: bool) {
        self.programmatic_depth = self.programmatic_depth.saturating_sub(1);
        if self.programmatic_depth == 0
            && dirty
            && let Some(hist) = self.active_hist_mut()
        {
            hist.current_state = hist.next_state;
            hist.next_state += 1;
        }
    }

    /// Whether the controller is currently inside a programmatic slot.
    #[must_use]
    pub fn in_programmatic(&self) -> bool {
        self.programmatic_depth > 0
    }

    // ------------------------------------------------------------------
    // Coalescing control
    // ------------------------------------------------------------------

    /// Prevent the next recorded transaction from coalescing with the previous
    /// undo entry (newline, explicit format/structure action, slot boundary).
    pub fn break_coalescing(&mut self) {
        if let Some(hist) = self.active_hist_mut() {
            hist.coalescing_broken = true;
        }
    }

    // ------------------------------------------------------------------
    // Recording
    // ------------------------------------------------------------------

    /// Record an applied transaction under the given merge group. Returns whether
    /// an entry was pushed; empty changes and programmatic/non-recordable nodes
    /// are deduplicated and do not enter the stack.
    pub fn record_applied(
        &mut self,
        applied: &AppliedTransaction,
        group: HistoryMergeGroup,
    ) -> bool {
        if !applied.change_set.document_changed() {
            return false;
        }
        self.record_inverse(applied.inverse.clone(), group)
    }

    /// Record an already-built inverse transaction under the given merge group.
    pub fn record_inverse(&mut self, inverse: Transaction, group: HistoryMergeGroup) -> bool {
        self.record_inverse_at(inverse, group, HistoryInstant::now())
    }

    /// Record an inverse transaction with an explicit timestamp (deterministic
    /// for tests; mirrors gpui-rich `push_inverse_grouped_at`).
    pub fn record_inverse_at(
        &mut self,
        inverse: Transaction,
        group: HistoryMergeGroup,
        timestamp: HistoryInstant,
    ) -> bool {
        if self.programmatic_depth > 0 {
            return false;
        }
        let capacity = self.capacity;
        let Some(hist) = self.active_hist_mut() else {
            return false;
        };
        if !hist.recordable || inverse.steps.is_empty() {
            return false;
        }

        // Redo mid-branch trim: a new action at a non-tail state drops the old
        // redo tail first (spec §5.2.3).
        hist.redo.clear();

        let state_before = hist.current_state;
        let state_after = hist.next_state;
        hist.next_state += 1;

        let can_coalesce = !hist.coalescing_broken
            && !matches!(group, HistoryMergeGroup::Atomic)
            && hist.undo.last().is_some_and(|prev| {
                prev.group == group && timestamp.duration_since(prev.timestamp) <= COALESCE_WINDOW
            });

        if can_coalesce {
            let Some(prev) = hist.undo.last_mut() else {
                return false;
            };
            // Execute the newer inverse first so undoing reverses edits in strict LIFO order.
            let mut combined_steps = inverse.steps;
            combined_steps.append(&mut prev.inverse.steps);
            prev.inverse.steps = combined_steps;
            if inverse.selection_before.is_some() {
                prev.inverse.selection_before = inverse.selection_before.clone();
            }
            prev.selection_after = inverse
                .selection_after
                .clone()
                .or_else(|| prev.selection_after.clone());
            prev.timestamp = timestamp;
            prev.state_after = state_after;
        } else {
            let selection_after = inverse.selection_after.clone();
            hist.undo.push(UndoEntry {
                inverse,
                group,
                timestamp,
                state_before,
                state_after,
                selection_after,
            });
        }

        hist.current_state = state_after;
        hist.coalescing_broken = false;

        // Capacity trim: drop the oldest head entries only; the current document
        // state is untouched (spec §6.2).
        while hist.undo.len() > capacity {
            hist.undo.remove(0);
        }
        true
    }

    // ------------------------------------------------------------------
    // Queries
    // ------------------------------------------------------------------

    #[must_use]
    pub fn can_undo(&self) -> bool {
        self.active_hist().is_some_and(|h| !h.undo.is_empty())
    }

    #[must_use]
    pub fn can_redo(&self) -> bool {
        self.active_hist().is_some_and(|h| !h.redo.is_empty())
    }

    /// Undo-stack length of the active node.
    #[must_use]
    pub fn undo_len(&self) -> usize {
        self.active_hist().map_or(0, |h| h.undo.len())
    }

    /// Redo-stack length of the active node.
    #[must_use]
    pub fn redo_len(&self) -> usize {
        self.active_hist().map_or(0, |h| h.redo.len())
    }

    /// Undo-stack length of an explicit node (node-isolation verification).
    #[must_use]
    pub fn undo_len_for(&self, node: NodeId) -> usize {
        self.nodes.get(&node).map_or(0, |h| h.undo.len())
    }

    /// Redo-stack length of an explicit node.
    #[must_use]
    pub fn redo_len_for(&self, node: NodeId) -> usize {
        self.nodes.get(&node).map_or(0, |h| h.redo.len())
    }

    // ------------------------------------------------------------------
    // Undo / redo playback (spec §6.3)
    // ------------------------------------------------------------------

    /// Undo the active node's top entry. The playback itself is a non-recorded
    /// slot: it never pushes a new undo entry. Selection restoration falls back
    /// to whatever the inverse transaction carries; a missing selection never panics.
    pub fn undo(&mut self, doc: &mut Document) -> Option<(ChangeSet, Option<DocumentSelection>)> {
        let hist = self.active_hist_mut()?;
        let entry = hist.undo.pop()?;
        hist.coalescing_broken = true;
        let target_selection = entry.selection_after.clone();
        let applied = doc.apply(entry.inverse);
        hist.current_state = entry.state_before;
        hist.redo.push(RedoEntry {
            transaction: applied.inverse,
            state_before: entry.state_before,
            state_after: entry.state_after,
        });
        Some((applied.change_set, target_selection))
    }

    /// Redo the active node's top entry. Playback is non-recorded.
    pub fn redo(&mut self, doc: &mut Document) -> Option<(ChangeSet, Option<DocumentSelection>)> {
        let hist = self.active_hist_mut()?;
        let entry = hist.redo.pop()?;
        hist.coalescing_broken = true;
        let target_selection = entry.transaction.selection_after.clone();
        let applied = doc.apply(entry.transaction);
        let selection_after = applied.inverse.selection_after.clone();
        hist.current_state = entry.state_after;
        hist.undo.push(UndoEntry {
            inverse: applied.inverse,
            group: HistoryMergeGroup::Atomic,
            timestamp: HistoryInstant::now(),
            selection_after,
            state_before: entry.state_before,
            state_after: entry.state_after,
        });
        Some((applied.change_set, target_selection))
    }

    // ------------------------------------------------------------------
    // Savepoint / dirty state (spec §7)
    // ------------------------------------------------------------------

    /// Capture the current document state as a savepoint token.
    #[must_use]
    pub fn savepoint(&self) -> Savepoint {
        Savepoint {
            states: self
                .nodes
                .iter()
                .map(|(id, hist)| (*id, hist.current_state))
                .collect(),
        }
    }

    /// Mark the current state as the saved (clean) state and break coalescing,
    /// mirroring gpui-rich `History::mark_saved`.
    pub fn mark_saved(&mut self) {
        let Some(hist) = self.active_hist_mut() else {
            return;
        };
        hist.saved_state = hist.current_state;
        hist.coalescing_broken = true;
    }

    /// Whether the current state differs from the last saved state.
    #[must_use]
    pub fn is_dirty(&self) -> bool {
        self.nodes
            .values()
            .any(|hist| hist.current_state != hist.saved_state)
    }

    /// Whether the current state differs from the captured savepoint.
    #[must_use]
    pub fn is_dirty_since(&self, savepoint: &Savepoint) -> bool {
        self.nodes.len() != savepoint.states.len()
            || self
                .nodes
                .iter()
                .any(|(id, hist)| savepoint.states.get(id) != Some(&hist.current_state))
    }

    // ------------------------------------------------------------------
    // Internal helpers
    // ------------------------------------------------------------------

    fn active_hist(&self) -> Option<&NodeHistory> {
        self.active.and_then(|id| self.nodes.get(&id))
    }

    fn active_hist_mut(&mut self) -> Option<&mut NodeHistory> {
        self.active.and_then(|id| self.nodes.get_mut(&id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_rich::model::block::BlockId;
    use gpui_rich::model::style::InlineStyle;
    use gpui_rich::model::transaction::Step;

    fn node(id: i64) -> NodeId {
        NodeId::new(id)
    }

    fn empty_tx() -> Transaction {
        Transaction::new(Vec::new())
    }

    fn typed_tx() -> Transaction {
        // A non-empty inverse; the concrete step is opaque to the controller.
        Transaction::new(vec![Step::ApplyInlineStyle {
            block_id: BlockId(1),
            range: 0..1,
            style: InlineStyle::default(),
        }])
    }

    #[test]
    fn default_capacity_is_clamped_to_spec_range() {
        assert_eq!(TxnController::with_defaults().capacity(), 10);
        assert_eq!(TxnController::new(0).capacity(), 1);
        assert_eq!(TxnController::new(99_999).capacity(), 10_000);
        assert_eq!(TxnController::new(37).capacity(), 37);
    }

    #[test]
    fn programmatic_slot_records_nothing_and_can_mark_dirty() {
        let mut ctl = TxnController::with_defaults();
        ctl.on_node_switched(node(1));
        ctl.begin_programmatic();
        assert!(ctl.in_programmatic());
        assert!(!ctl.record_inverse(typed_tx(), HistoryMergeGroup::Atomic));
        assert_eq!(ctl.undo_len(), 0);
        ctl.end_programmatic(true);
        assert!(!ctl.in_programmatic());
        assert!(ctl.is_dirty());
        assert_eq!(ctl.undo_len(), 0);
    }

    #[test]
    fn empty_transaction_is_deduplicated() {
        let mut ctl = TxnController::with_defaults();
        ctl.on_node_switched(node(1));
        assert!(!ctl.record_inverse(
            empty_tx(),
            HistoryMergeGroup::Typing {
                block_id: BlockId(1)
            }
        ));
        assert_eq!(ctl.undo_len(), 0);
    }

    #[test]
    fn atomic_entries_never_coalesce() {
        let mut ctl = TxnController::with_defaults();
        ctl.on_node_switched(node(1));
        let now = HistoryInstant::now();
        assert!(ctl.record_inverse_at(typed_tx(), HistoryMergeGroup::Atomic, now,));
        assert!(ctl.record_inverse_at(typed_tx(), HistoryMergeGroup::Atomic, now,));
        assert_eq!(ctl.undo_len(), 2);
    }

    #[test]
    fn same_group_within_window_coalesces() {
        let mut ctl = TxnController::with_defaults();
        ctl.on_node_switched(node(1));
        let now = HistoryInstant::now();
        let block = BlockId(7);
        assert!(ctl.record_inverse_at(
            typed_tx(),
            HistoryMergeGroup::Typing { block_id: block },
            now,
        ));
        assert!(ctl.record_inverse_at(
            typed_tx(),
            HistoryMergeGroup::Typing { block_id: block },
            now,
        ));
        assert_eq!(ctl.undo_len(), 1);
    }

    #[test]
    fn break_coalescing_separates_typing_bursts() {
        let mut ctl = TxnController::with_defaults();
        ctl.on_node_switched(node(1));
        let now = HistoryInstant::now();
        let block = BlockId(7);
        ctl.record_inverse_at(
            typed_tx(),
            HistoryMergeGroup::Typing { block_id: block },
            now,
        );
        ctl.break_coalescing();
        ctl.record_inverse_at(
            typed_tx(),
            HistoryMergeGroup::Typing { block_id: block },
            now,
        );
        assert_eq!(ctl.undo_len(), 2);
    }

    #[test]
    fn capacity_trims_oldest_head_only() {
        let mut ctl = TxnController::new(3);
        ctl.on_node_switched(node(1));
        let now = HistoryInstant::now();
        for _ in 1..=5 {
            ctl.record_inverse_at(typed_tx(), HistoryMergeGroup::Atomic, now);
        }
        assert_eq!(ctl.undo_len(), 3);
    }

    #[test]
    fn redo_tail_is_cleared_on_new_action() {
        let mut ctl = TxnController::with_defaults();
        ctl.on_node_switched(node(1));
        let now = HistoryInstant::now();
        ctl.record_inverse_at(typed_tx(), HistoryMergeGroup::Atomic, now);
        ctl.record_inverse_at(typed_tx(), HistoryMergeGroup::Atomic, now);
        // Undo once (move the popped entry to the redo stack, mirroring the
        // playback path), then push a new action: the redo tail must be discarded.
        // The document apply playback itself is exercised in the integration tests.
        let hist = ctl.nodes.get_mut(&node(1)).expect("node history");
        let popped = hist.undo.pop().expect("undo entry");
        hist.redo.push(RedoEntry {
            transaction: typed_tx(),
            state_before: popped.state_before,
            state_after: popped.state_after,
        });
        assert!(ctl.can_redo());
        ctl.record_inverse_at(typed_tx(), HistoryMergeGroup::Atomic, now);
        assert!(!ctl.can_redo());
    }

    #[test]
    fn nodes_are_isolated_and_removal_releases_history() {
        let mut ctl = TxnController::with_defaults();
        ctl.on_node_switched(node(1));
        ctl.record_inverse(typed_tx(), HistoryMergeGroup::Atomic);
        ctl.on_node_switched(node(2));
        ctl.record_inverse(typed_tx(), HistoryMergeGroup::Atomic);
        assert_eq!(ctl.undo_len_for(node(1)), 1);
        assert_eq!(ctl.undo_len_for(node(2)), 1);

        ctl.on_node_switched(node(1));
        assert_eq!(ctl.undo_len(), 1);
        ctl.on_node_removed(node(1));
        assert_eq!(ctl.undo_len_for(node(1)), 0);
        assert_eq!(ctl.undo_len_for(node(2)), 1);
    }

    #[test]
    fn savepoint_tracks_clean_and_dirty_state() {
        let mut ctl = TxnController::with_defaults();
        ctl.on_node_switched(node(1));
        ctl.mark_saved();
        assert!(!ctl.is_dirty());
        let sp = ctl.savepoint();
        ctl.record_inverse(typed_tx(), HistoryMergeGroup::Atomic);
        assert!(ctl.is_dirty());
        assert!(ctl.is_dirty_since(&sp));
        ctl.mark_saved();
        assert!(!ctl.is_dirty());
        // The old token still correctly reports dirty; the refreshed token is clean.
        assert!(ctl.is_dirty_since(&sp));
        let refreshed = ctl.savepoint();
        assert!(!ctl.is_dirty_since(&refreshed));
    }

    #[test]
    fn non_recordable_node_skips_recording() {
        let mut ctl = TxnController::with_defaults();
        ctl.on_node_switched(node(1));
        ctl.set_node_recordable(node(1), false);
        assert!(!ctl.record_inverse(typed_tx(), HistoryMergeGroup::Atomic));
        assert_eq!(ctl.undo_len(), 0);
    }
}

//! Per-node undo/redo state machine, aligned with upstream `CtStateMachine`
//! (`out/oracle-src/src/ct/ct_state_machine.cc`).
//!
//! The module is pure logic: it owns no view, no document tree and no
//! configuration read. The adapter supplies the current-node snapshot on every
//! state write (`update_state` / `text_variation`), and consumes the returned
//! [`NodeState`] snapshots to restore the buffer through the T5.x bridge.
//!
//! Behavior rules mirror `ct_state_machine.cc:235-466`:
//! - visited-node list dedup-append with forward-branch truncation;
//! - input-merge indicator 0/1/2; newline shortcut;
//! - non-last state persists first, then restores the not-undoable flag;
//! - duplicate state deduplication, oldest eviction over the undo limit;
//! - cursor / scroll write-back only while `indicator == 0`.

use ct_core::NodeId;
use std::collections::HashMap;

/// Anchored-object snapshot; the seven upstream widget kinds. Equality follows
/// each upstream `equal()` comparison (`ct_state_machine.cc:36-191`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WidgetState {
    ImagePng {
        offset: i32,
        justification: String,
        link: String,
        blob: Vec<u8>,
    },
    Anchor {
        offset: i32,
        justification: String,
        name: String,
        exp_coll: String,
    },
    Latex {
        offset: i32,
        justification: String,
        text: String,
        unique_id: usize,
    },
    EmbFile {
        offset: i32,
        justification: String,
        file_name: String,
        raw_blob: Vec<u8>,
        time_seconds: i64,
        unique_id: usize,
        path_last_multi_file: String,
    },
    Codebox {
        offset: i32,
        justification: String,
        content: String,
        syntax: String,
        width: i32,
        height: i32,
        width_in_pixels: bool,
        brackets: bool,
        show_num: bool,
    },
    TableLight(TableState),
    TableHeavy(TableState),
}

/// Table snapshot shared by light and heavy table widgets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableState {
    pub offset: i32,
    pub justification: String,
    pub col_width_default: i32,
    pub col_widths: Vec<i32>,
    pub rows: Vec<Vec<String>>,
    pub curr_row: usize,
    pub curr_col: usize,
}

/// One undo/redo snapshot of a node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodeState {
    pub cursor_pos: i32,
    pub v_adj_val: i32,
    pub buffer_xml: String,
    pub widgets: Vec<WidgetState>,
}

/// Current-node snapshot supplied by the adapter when writing a state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodeSnapshot {
    pub buffer_xml: String,
    pub widgets: Vec<WidgetState>,
    pub cursor_pos: i32,
    pub v_adj_val: i32,
    pub rich_text: bool,
}

impl From<&NodeSnapshot> for NodeState {
    fn from(snapshot: &NodeSnapshot) -> Self {
        Self {
            cursor_pos: snapshot.cursor_pos,
            v_adj_val: snapshot.v_adj_val,
            buffer_xml: snapshot.buffer_xml.clone(),
            widgets: snapshot.widgets.clone(),
        }
    }
}

/// Per-node undo/redo bookkeeping kept inside the state machine.
#[derive(Debug, Clone)]
struct PerNode {
    states: Vec<NodeState>,
    index: usize,
    /// 0: current buffer state saved; 1: non-alphanumeric transition;
    /// 2: alphanumeric transition (`ct_state_machine.cc:325-331`).
    indicator: u8,
    /// Last snapshot handed to the machine; lets the implicit state capture in
    /// `requested_state_previous` reuse the current buffer without a fresh
    /// adapter call.
    last_snapshot: Option<NodeSnapshot>,
}

/// State machine failures (currently reserved for adapter-level error
/// mapping; pure methods return `None` instead of failing).
#[derive(Debug, thiserror::Error)]
pub enum StateMachineError {
    #[error("node {0} has no state record")]
    UnknownNode(String),
}

/// Undo/redo + visited-node navigation state machine.
#[derive(Debug, Clone)]
pub struct StateMachine {
    nodes: HashMap<NodeId, PerNode>,
    visited: Vec<NodeId>,
    visited_idx: i32,
    go_bk_fw_active: bool,
    not_undoable: bool,
    limit_undoable: usize,
}

impl StateMachine {
    /// Construct the machine. `limit_undoable` mirrors the upstream
    /// `limitUndoableSteps` config and is injected by the adapter (OBS-04);
    /// the module never reads the configuration itself.
    pub fn new(limit_undoable: usize) -> Self {
        Self {
            nodes: HashMap::new(),
            visited: Vec::new(),
            visited_idx: -1,
            go_bk_fw_active: false,
            not_undoable: false,
            limit_undoable,
        }
    }

    /// Clear the visited list and every node record (`reset()`, `cc:245-250`).
    pub fn reset(&mut self) {
        self.visited.clear();
        self.visited_idx = -1;
        self.nodes.clear();
    }

    /// Previous visited node; `None` at the head of the list (upstream `-1`).
    pub fn requested_visited_previous(&mut self) -> Option<NodeId> {
        if self.visited_idx <= 0 {
            return None;
        }
        self.visited_idx -= 1;
        self.visited.get(self.visited_idx as usize).copied()
    }

    /// Next visited node; `None` at the tail (upstream `-1`).
    pub fn requested_visited_next(&mut self) -> Option<NodeId> {
        let last = self.visited.len() as i32 - 1;
        if self.visited_idx != -1 && self.visited_idx < last {
            self.visited_idx += 1;
            self.visited.get(self.visited_idx as usize).copied()
        } else {
            None
        }
    }

    /// Node selection changed. `active` mirrors upstream `user_active()`;
    /// `go_bk_fw_active` marks a back/forward navigation traversal.
    pub fn node_selected_changed(&mut self, id: NodeId, active: bool) {
        // ROOT (0) and non-positive ids are ignored for the visited list.
        if id.is_root() || id.raw() <= 0 {
            self.ensure_node(id);
            return;
        }

        if active && !self.go_bk_fw_active {
            let last_index = self.visited.len() as i32 - 1;
            if self.visited_idx != last_index {
                // Truncate the forward branch after the current entry.
                let retain = (self.visited_idx + 1) as usize;
                self.visited.truncate(retain);
            }
            self.visited.retain(|&existing| existing != id);
            self.visited.push(id);
            self.visited_idx = self.visited.len() as i32 - 1;
        }

        self.ensure_node(id);
    }

    /// Text insertion/removal merged into the undo history (`cc:306-333`).
    pub fn text_variation(&mut self, id: NodeId, varied_text: &str, snapshot: &NodeSnapshot) {
        self.ensure_node(id);
        let is_last = self.curr_index_is_last_index(id);

        // Non-last state: persist the current state first, holding the
        // not-undoable flag across the scope (paste-html scenario).
        if !is_last {
            let saved_not_undoable = self.not_undoable;
            self.not_undoable = false;
            self.update_state(id, snapshot);
            self.not_undoable = saved_not_undoable;
            return;
        }

        // Newline forces a state boundary regardless of indicator.
        if varied_text.contains('\n') || varied_text.contains('\r') {
            self.update_state(id, snapshot);
            return;
        }

        let is_alphanum = varied_text.chars().any(char::is_alphanumeric);
        let Some(node) = self.nodes.get_mut(&id) else {
            return;
        };
        if node.indicator < 2 {
            node.indicator = u8::from(is_alphanum) + 1;
        } else if !is_alphanum {
            self.update_state(id, snapshot);
        }
    }

    /// Previous state, if one exists (`cc:335-345`).
    pub fn requested_state_previous(&mut self, id: NodeId) -> Option<&NodeState> {
        if self.curr_index_is_last_index(id)
            && let Some(snapshot) = self.nodes.get(&id).and_then(|n| n.last_snapshot.clone())
        {
            self.update_state(id, &snapshot);
        }
        let node = self.nodes.get(&id)?;
        if node.index > 0 {
            let node = self.nodes.get_mut(&id)?;
            node.index -= 1;
            self.nodes.get(&id).map(|n| &n.states[n.index])
        } else {
            None
        }
    }

    /// Current state of the node, if recorded (`cc:348-351`).
    pub fn requested_state_current(&self, id: NodeId) -> Option<&NodeState> {
        self.nodes.get(&id).map(|n| &n.states[n.index])
    }

    /// Next (redo) state, if one exists (`cc:354-361`).
    pub fn requested_state_subsequent(&mut self, id: NodeId) -> Option<&NodeState> {
        let node = self.nodes.get(&id)?;
        if node.index < node.states.len() - 1 {
            let node = self.nodes.get_mut(&id)?;
            node.index += 1;
            self.nodes.get(&id).map(|n| &n.states[n.index])
        } else {
            None
        }
    }

    /// Remove the node's state record and any visited-list entry (`cc:364-372`).
    pub fn delete_states(&mut self, id: NodeId) {
        self.nodes.remove(&id);
        if self.visited.contains(&id) {
            self.visited.retain(|&existing| existing != id);
            self.visited_idx = self.visited.len() as i32 - 1;
        }
    }

    /// Whether the current index points at the last stored state.
    pub fn curr_index_is_last_index(&self, id: NodeId) -> bool {
        match self.nodes.get(&id) {
            Some(node) => node.index == node.states.len() - 1,
            None => false,
        }
    }

    /// Mark/unmark the not-undoable timeslot; every state write and cursor
    /// write-back is short-circuited while it is set.
    pub fn set_not_undoable(&mut self, value: bool) {
        self.not_undoable = value;
    }

    /// Current not-undoable timeslot flag.
    pub fn not_undoable(&self) -> bool {
        self.not_undoable
    }

    /// Persist a state for the node (`cc:398-443`).
    pub fn update_state(&mut self, id: NodeId, snapshot: &NodeSnapshot) {
        if self.not_undoable || !snapshot.rich_text {
            return;
        }
        self.ensure_node(id);
        let node = match self.nodes.get_mut(&id) {
            Some(node) => node,
            None => return,
        };

        // Non-last state: drop the forward branch before appending.
        if !node.states.is_empty() && node.index != node.states.len() - 1 {
            node.states.truncate(node.index + 1);
        }

        let new_state = NodeState::from(snapshot);
        if let Some(last) = node.states.last()
            && last.buffer_xml == new_state.buffer_xml
            && last.widgets == new_state.widgets
        {
            return; // duplicate state: keep the existing snapshot
        }

        node.states.push(new_state);
        while node.states.len() > self.limit_undoable {
            node.states.remove(0);
        }
        node.index = node.states.len().saturating_sub(1);
        node.indicator = 0;
        node.last_snapshot = Some(snapshot.clone());
    }

    /// Write back the cursor position on the current state (`cc:444-454`).
    /// Short-circuited by the not-undoable timeslot, missing record, or a
    /// non-zero indicator.
    pub fn update_curr_state_cursor_pos(&mut self, id: NodeId, cursor_pos: i32) {
        if self.not_undoable {
            return;
        }
        let Some(node) = self.nodes.get_mut(&id) else {
            return;
        };
        if node.indicator == 0 {
            node.states[node.index].cursor_pos = cursor_pos;
        }
    }

    /// Write back the vertical scroll adjustment on the current state
    /// (`cc:456-466`).
    pub fn update_curr_state_v_adj_val(&mut self, id: NodeId, v_adj_val: i32) {
        if self.not_undoable {
            return;
        }
        let Some(node) = self.nodes.get_mut(&id) else {
            return;
        };
        if node.indicator == 0 {
            node.states[node.index].v_adj_val = v_adj_val;
        }
    }

    /// Mark the back/forward navigation traversal flag.
    pub fn set_go_bk_fw_active(&mut self, value: bool) {
        self.go_bk_fw_active = value;
    }

    /// Current visited-node list, in navigation order.
    pub fn visited_nodes(&self) -> &[NodeId] {
        &self.visited
    }

    /// Replace the visited list and point the index at its tail (upstream
    /// `set_visited_nodes_list`, `h:206-209`).
    pub fn set_visited_nodes(&mut self, list: Vec<NodeId>) {
        self.visited = list;
        self.visited_idx = self.visited.len() as i32 - 1;
    }

    /// Lazily create the per-node baseline record on first sight.
    fn ensure_node(&mut self, id: NodeId) {
        self.nodes.entry(id).or_insert_with(|| PerNode {
            states: vec![NodeState {
                cursor_pos: 0,
                v_adj_val: 0,
                buffer_xml: String::new(),
                widgets: Vec::new(),
            }],
            index: 0,
            indicator: 0,
            last_snapshot: None,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snapshot(buffer_xml: &str, rich_text: bool) -> NodeSnapshot {
        NodeSnapshot {
            buffer_xml: buffer_xml.to_string(),
            widgets: Vec::new(),
            cursor_pos: 0,
            v_adj_val: 0,
            rich_text,
        }
    }

    #[test]
    fn s01_lazy_baseline_state_current() {
        let mut machine = StateMachine::new(10);
        let id = NodeId::new(1);
        machine.node_selected_changed(id, true);
        let current = machine
            .requested_state_current(id)
            .expect("baseline record");
        assert_eq!(current.buffer_xml, "");
        assert!(machine.requested_state_previous(id).is_none());
        assert!(machine.requested_state_subsequent(id).is_none());
    }

    #[test]
    fn s02_visited_dedup_and_navigation_suppressed() {
        let mut machine = StateMachine::new(10);
        let a = NodeId::new(1);
        let b = NodeId::new(2);
        let c = NodeId::new(3);
        machine.node_selected_changed(a, true);
        machine.node_selected_changed(b, true);
        machine.node_selected_changed(c, true);
        machine.node_selected_changed(a, true); // revisit: dedup, appended at tail
        assert_eq!(
            machine.visited_nodes(),
            &[b, c, a],
            "revisit removes the earlier entry"
        );

        // Back/forward traversal must not append to the visited list.
        machine.set_go_bk_fw_active(true);
        machine.node_selected_changed(b, true);
        machine.set_go_bk_fw_active(false);
        assert_eq!(machine.visited_nodes(), &[b, c, a]);
    }

    #[test]
    fn s03_forward_branch_truncated_on_selection() {
        let mut machine = StateMachine::new(10);
        let a = NodeId::new(1);
        let b = NodeId::new(2);
        let c = NodeId::new(3);
        machine.node_selected_changed(a, true);
        machine.node_selected_changed(b, true);
        machine.node_selected_changed(c, true);
        // Walk back to b, then select a new node: c's forward branch is dropped.
        machine.requested_visited_previous(); // b
        machine.requested_visited_previous(); // a
        let d = NodeId::new(4);
        machine.node_selected_changed(d, true);
        assert_eq!(machine.visited_nodes(), &[a, d]);
    }

    #[test]
    fn s04_duplicate_state_not_stored() {
        let mut machine = StateMachine::new(10);
        let id = NodeId::new(1);
        let snap = snapshot("doc-v1", true);
        machine.update_state(id, &snap);
        machine.update_state(id, &snap);
        let node = machine.nodes.get(&id).expect("record");
        assert_eq!(node.states.len(), 2, "baseline + one persisted state");
    }

    #[test]
    fn s05_indicator_merge_alphanum_and_delimiter() {
        let mut machine = StateMachine::new(10);
        let id = NodeId::new(1);
        let snap = snapshot("doc", true);
        machine.text_variation(id, "a", &snap);
        assert_eq!(machine.nodes.get(&id).unwrap().indicator, 2);
        assert_eq!(machine.nodes.get(&id).unwrap().states.len(), 1); // still baseline
        machine.text_variation(id, "b", &snap); // alnum, still merged
        assert_eq!(machine.nodes.get(&id).unwrap().states.len(), 1);
        machine.text_variation(id, " ", &snap); // delimiter at indicator 2 -> persist
        assert_eq!(machine.nodes.get(&id).unwrap().states.len(), 2);
        assert_eq!(machine.nodes.get(&id).unwrap().indicator, 0);
    }

    #[test]
    fn s06_newline_forces_state_boundary() {
        let mut machine = StateMachine::new(10);
        let id = NodeId::new(1);
        let snap = snapshot("doc", true);
        machine.text_variation(id, "x", &snap);
        let before = machine.nodes.get(&id).unwrap().states.len();
        machine.text_variation(id, "\n", &snap);
        let after = machine.nodes.get(&id).unwrap().states.len();
        assert!(after > before);
    }

    #[test]
    fn s07_non_last_state_persists_flag_restored() {
        let mut machine = StateMachine::new(10);
        let id = NodeId::new(1);
        machine.update_state(id, &snapshot("v1", true));
        machine.update_state(id, &snapshot("v2", true));
        // Walk back so the index is no longer the last state.
        assert!(machine.requested_state_previous(id).is_some());
        assert!(!machine.curr_index_is_last_index(id));

        machine.set_not_undoable(true);
        let snap2 = snapshot("v3", true);
        machine.text_variation(id, "x", &snap2);
        assert!(machine.not_undoable(), "flag restored after scope");
        let node = machine.nodes.get(&id).unwrap();
        assert_eq!(node.states.last().unwrap().buffer_xml, "v3");
    }

    #[test]
    fn s08_undo_redo_boundaries() {
        let mut machine = StateMachine::new(10);
        let id = NodeId::new(1);
        machine.update_state(id, &snapshot("v1", true));
        machine.update_state(id, &snapshot("v2", true));
        machine.update_state(id, &snapshot("v3", true));
        // Baseline + v1/v2/v3: four states; previous walks v2, v1, baseline, then None.
        assert!(machine.requested_state_previous(id).is_some());
        assert!(machine.requested_state_previous(id).is_some());
        assert!(machine.requested_state_previous(id).is_some());
        assert!(machine.requested_state_previous(id).is_none());
        // Redo walks v1, v2, v3, then None.
        assert!(machine.requested_state_subsequent(id).is_some());
        assert!(machine.requested_state_subsequent(id).is_some());
        assert!(machine.requested_state_subsequent(id).is_some());
        assert!(machine.requested_state_subsequent(id).is_none());
    }

    #[test]
    fn s09_eviction_over_limit() {
        let mut machine = StateMachine::new(3);
        let id = NodeId::new(1);
        for n in 1..=5 {
            machine.update_state(id, &snapshot(&format!("v{n}"), true));
        }
        let node = machine.nodes.get(&id).unwrap();
        assert!(node.states.len() <= 3);
        assert_eq!(node.states.last().unwrap().buffer_xml, "v5");
    }

    #[test]
    fn s10_not_undoable_short_circuits_writes() {
        let mut machine = StateMachine::new(10);
        let id = NodeId::new(1);
        machine.node_selected_changed(id, true); // lazily register the baseline record
        machine.set_not_undoable(true);
        machine.update_state(id, &snapshot("v1", true));
        machine.update_curr_state_cursor_pos(id, 42);
        machine.update_curr_state_v_adj_val(id, 7);
        let node = machine.nodes.get(&id).unwrap();
        assert_eq!(node.states.len(), 1); // baseline only
        assert_eq!(node.states[0].cursor_pos, 0);
        assert_eq!(node.states[0].v_adj_val, 0);
    }

    #[test]
    fn s11_cursor_writeback_only_indicator_zero() {
        let mut machine = StateMachine::new(10);
        let id = NodeId::new(1);
        let snap = snapshot("doc", true);
        machine.text_variation(id, "x", &snap); // indicator 2
        machine.update_curr_state_cursor_pos(id, 42);
        assert_eq!(machine.nodes.get(&id).unwrap().states[0].cursor_pos, 0);
        machine.nodes.get_mut(&id).unwrap().indicator = 0;
        machine.update_curr_state_cursor_pos(id, 42);
        assert_eq!(machine.nodes.get(&id).unwrap().states[0].cursor_pos, 42);
    }

    #[test]
    fn s12_delete_states_removes_record_and_visited() {
        let mut machine = StateMachine::new(10);
        let a = NodeId::new(1);
        let b = NodeId::new(2);
        machine.node_selected_changed(a, true);
        machine.node_selected_changed(b, true);
        machine.delete_states(a);
        assert!(!machine.nodes.contains_key(&a));
        assert_eq!(machine.visited_nodes(), &[b]);
        machine.delete_states(b);
        assert!(machine.visited_nodes().is_empty());
        assert!(!machine.nodes.contains_key(&b));
    }

    #[test]
    fn s13_unrecorded_node_and_root_boundaries() {
        let mut machine = StateMachine::new(10);
        let unknown = NodeId::new(99);
        assert!(machine.requested_state_current(unknown).is_none());
        assert!(machine.requested_state_previous(unknown).is_none());
        assert!(machine.requested_state_subsequent(unknown).is_none());

        machine.node_selected_changed(NodeId::ROOT, true);
        assert!(machine.visited_nodes().is_empty());
    }
}

//! Per-node section view/history cache (spec `multi-node-edit.md` §4, §6).
//!
//! The cache owns one [`TxnController`] and keeps a [`SectionBinding`] per bound
//! node. Lifecycle hooks (`on_node_switched` / `on_node_removed`) are delegated
//! to the T5.2 controller, so history per node survives focus changes and is
//! released when the node disappears. The controller is the only entry point
//! into undo/redo; this module never touches a view History directly.

use std::collections::BTreeMap;
use std::fmt;

use ct_core::{Document, NodeId};

use super::binding::{EditKind, SectionBinding, SectionError, ViewHandle};
use crate::txn::TxnController;

/// Per-node section cache shared by the multi-node container and the resident
/// single-editor path.
pub struct SectionViewCache {
    txn: TxnController,
    bindings: BTreeMap<NodeId, SectionBinding>,
    active: Option<NodeId>,
}

impl fmt::Debug for SectionViewCache {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SectionViewCache")
            .field("bindings", &self.bindings)
            .field("active", &self.active)
            .finish_non_exhaustive()
    }
}

impl Default for SectionViewCache {
    fn default() -> Self {
        Self::new()
    }
}

impl SectionViewCache {
    /// Build a cache with the default T5.2 controller capacity.
    pub fn new() -> Self {
        Self {
            txn: TxnController::with_defaults(),
            bindings: BTreeMap::new(),
            active: None,
        }
    }

    /// Bind a section record for `node_id`. Fails when a record already exists;
    /// the previous record must be released via [`Self::unbind`] / [`Self::remove`]
    /// before rebinding.
    pub fn bind(
        &mut self,
        node_id: NodeId,
        view_handle: Option<ViewHandle>,
        readonly: bool,
        recordable: bool,
        generation: u64,
    ) -> Result<(), SectionError> {
        if self.bindings.contains_key(&node_id) {
            return Err(SectionError::AlreadyBound(node_id));
        }
        let mut binding = SectionBinding::new(node_id);
        binding.bind(view_handle, readonly, recordable, generation);
        self.bindings.insert(node_id, binding);
        self.txn.set_node_recordable(node_id, recordable);
        Ok(())
    }

    /// Detach the section view connections without releasing node history.
    pub fn unbind(&mut self, node_id: NodeId) {
        if let Some(binding) = self.bindings.get_mut(&node_id) {
            binding.unbind();
        }
    }

    /// Record focus on `node_id`; delegates to the T5.2 `on_node_switched` hook.
    ///
    /// History for the previously focused node stays in place (spec §5.3:
    /// switched-away history is retained and restored on return).
    pub fn focus(&mut self, node_id: NodeId) -> Result<(), SectionError> {
        if !self.bindings.contains_key(&node_id) {
            return Err(SectionError::NotBound(node_id));
        }
        self.txn.on_node_switched(node_id);
        self.active = Some(node_id);
        Ok(())
    }

    /// Release the node's record and its undo/redo history; other nodes' stacks
    /// are untouched (spec §6.1: deleting a node frees only its own history).
    pub fn remove(&mut self, node_id: NodeId) {
        self.txn.on_node_removed(node_id);
        self.bindings.remove(&node_id);
        if self.active == Some(node_id) {
            self.active = None;
        }
    }

    /// Section record for `node_id`, if bound.
    pub fn binding(&self, node_id: NodeId) -> Option<&SectionBinding> {
        self.bindings.get(&node_id)
    }

    /// Read-only state of a bound node; unbound nodes report `false` so the
    /// resident editor path is not silently locked.
    pub fn is_readonly(&self, node_id: NodeId) -> bool {
        self.bindings
            .get(&node_id)
            .map(|b| b.readonly)
            .unwrap_or(false)
    }

    /// Whether the section accepts a section-local command of `kind`.
    pub fn allows(&self, node_id: NodeId, kind: EditKind) -> bool {
        match self.bindings.get(&node_id) {
            Some(binding) => binding.allows(kind),
            None => false,
        }
    }

    /// Currently focused bound node, if any.
    pub fn active_node(&self) -> Option<NodeId> {
        self.active
    }

    /// Undo entry count for `node_id` (isolated stack).
    pub fn undo_len_for(&self, node_id: NodeId) -> usize {
        self.txn.undo_len_for(node_id)
    }

    /// Redo entry count for `node_id` (isolated stack).
    pub fn redo_len_for(&self, node_id: NodeId) -> usize {
        self.txn.redo_len_for(node_id)
    }

    /// Access the underlying T5.2 controller for section-local record/undo/redo
    /// entry points. Section commands go through this controller; bypassing it
    /// to touch a view History is prohibited (spec §6.1).
    pub fn txn_mut(&mut self) -> &mut TxnController {
        &mut self.txn
    }

    /// Whether all selected roots share one parent (bulk move gate, spec §2.1.5).
    ///
    /// An empty root set or a single root is considered same-parent by default;
    /// the action layer still validates the concrete move target.
    pub fn roots_share_parent(roots: &[NodeId], doc: &Document) -> bool {
        let mut parent: Option<NodeId> = None;
        for &root in roots {
            let Ok(p) = doc.tree.parent_of(root) else {
                return false;
            };
            match parent {
                None => parent = Some(p),
                Some(prev) if prev != p => return false,
                Some(_) => {}
            }
        }
        true
    }
}

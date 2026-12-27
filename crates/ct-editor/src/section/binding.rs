//! Per-section binding and read-only policy (spec `multi-node-edit.md` §4, §7).
//!
//! A [`SectionBinding`] ties one editor view instance (opaque [`ViewHandle`]) to
//! one node id, records the read-only / recordable flags captured at bind time,
//! and exposes the read-only action gate. The GPUI view entity itself is owned
//! by the view layer; this crate keeps only the numeric handle so the lifecycle,
//! policy and history isolation can be exercised headless (spec §10 M1–M5).

use std::error::Error;
use std::fmt;

use ct_core::NodeId;

/// Opaque handle to an injected editor view instance.
///
/// The production GPUI wiring attaches the real `Entity<RichDocumentView>` behind
/// this handle; v1 keeps the handle numeric. The section record never dereferences
/// the handle on its own; callbacks arrive through the view layer with the handle
/// and generation id (spec §4.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ViewHandle(pub usize);

/// Kinds of section-local commands gated by the read-only policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditKind {
    /// Text insertion / deletion / caret movement.
    Edit,
    /// Character / paragraph formatting.
    Format,
    /// Structural deletion of the node or its children.
    Delete,
    /// Plain / rich paste.
    Paste,
    /// Structural section-local editing (table edit, codebox resize, object edit).
    Structural,
}

/// One bound section: node id, view handle, captured policy flags and the
/// generation id captured when the record was attached.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SectionBinding {
    /// Node this section renders.
    pub node_id: NodeId,
    /// Injected editor view instance; `None` while the resident editor has not
    /// been handed a per-section view.
    pub view_handle: Option<ViewHandle>,
    /// Read-only state captured from the node data at bind time.
    pub readonly: bool,
    /// Whether the node history is recordable (spec §6.1: recordable flag).
    pub recordable: bool,
    /// Whether the focus / height / buffer change connections are attached.
    pub connected: bool,
    /// Generation of the multi-node container this record was attached under.
    pub generation: u64,
}

impl SectionBinding {
    /// Create an unbound record for `node_id`.
    pub fn new(node_id: NodeId) -> Self {
        Self {
            node_id,
            view_handle: None,
            readonly: false,
            recordable: true,
            connected: false,
            generation: 0,
        }
    }

    /// Bind the section to an injected view instance and capture the policy
    /// flags. Re-binding replaces the previous handle; callers must have torn
    /// down the old record before reusing a view instance.
    pub fn bind(
        &mut self,
        view_handle: Option<ViewHandle>,
        readonly: bool,
        recordable: bool,
        generation: u64,
    ) {
        self.view_handle = view_handle;
        self.readonly = readonly;
        self.recordable = recordable;
        self.connected = true;
        self.generation = generation;
    }

    /// Detach the connections and drop the view handle.
    pub fn unbind(&mut self) {
        self.view_handle = None;
        self.connected = false;
    }

    /// Whether the section accepts a command of `kind`.
    ///
    /// Read-only sections keep selection, scrolling, link opening and copy
    /// (spec §5.1 of `readonly-render.md`); every editing/format/delete/paste/
    /// structural command is rejected. Bulk read-only toggle is the exception
    /// handled by the action layer, not this gate.
    pub fn allows(&self, kind: EditKind) -> bool {
        match kind {
            EditKind::Edit
            | EditKind::Format
            | EditKind::Delete
            | EditKind::Paste
            | EditKind::Structural => !self.readonly,
        }
    }
}

/// Section-layer errors, reported through the error exit rather than panicking.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SectionError {
    /// No section record exists for the node.
    NotBound(NodeId),
    /// A record already exists for the node; teardown must release it first.
    AlreadyBound(NodeId),
}

impl fmt::Display for SectionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SectionError::NotBound(id) => write!(f, "section for node {id:?} is not bound"),
            SectionError::AlreadyBound(id) => write!(f, "section for node {id:?} is already bound"),
        }
    }
}

impl Error for SectionError {}

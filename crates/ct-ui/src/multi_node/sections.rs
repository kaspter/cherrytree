//! Section records and lifecycle helpers for the multi-node container.
//!
//! Spec: `multi-node-edit.md` §3 (selection flow), §4 (ownership/lifetime),
//! §8 (paging), §9 (presentation).

use ct_core::NodeId;

use super::paging;

/// One rendered section on the current page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SectionRecord {
    /// Node this section renders.
    pub node_id: NodeId,
    /// Injected editor view instance; `None` for the resident editor when the
    /// section has not been handed a per-section view.
    pub view_handle: Option<usize>,
    /// Section title text (node name or ancestor path, per prefs).
    pub title: String,
    /// Whether a separator line precedes this section.
    pub has_separator: bool,
    /// Per-section scroller height in restricted mode; `None` uses the outer
    /// scroller.
    pub scroller_height: Option<usize>,
    /// Whether Scroll Beyond Last Line applies to this section; true only for
    /// the last rendered section (spec §9).
    pub scroll_beyond_last_line: bool,
    /// Read-only state captured at bind time.
    pub readonly: bool,
    /// Whether the focus / height / buffer connections are attached.
    pub connected: bool,
    /// Generation the record was attached under; stale callbacks are dropped
    /// when it does not match the current container generation.
    pub generation: u64,
}

impl SectionRecord {
    /// Create a record for `node_id` with presentation captured at bind time.
    pub fn new(
        node_id: NodeId,
        title: String,
        readonly: bool,
        generation: u64,
        scroller_height: Option<usize>,
        scroll_beyond_last_line: bool,
    ) -> Self {
        Self {
            node_id,
            view_handle: None,
            title,
            has_separator: true,
            scroller_height,
            scroll_beyond_last_line,
            readonly,
            connected: true,
            generation,
        }
    }

    /// Whether the record belongs to a previous container generation.
    #[must_use]
    pub fn is_stale(&self, generation: u64) -> bool {
        self.generation != generation
    }
}

/// Pick the resident editor instance node for a page (spec §4.2 reuse order):
/// 1. the previously active node, if it is on the page;
/// 2. the tree cursor node, if it is on the page;
/// 3. the first node on the page.
#[must_use]
pub fn choose_resident(
    page: &[NodeId],
    active: Option<NodeId>,
    cursor: Option<NodeId>,
) -> Option<NodeId> {
    if page.is_empty() {
        return None;
    }
    if let Some(active) = active {
        if page.contains(&active) {
            return Some(active);
        }
    }
    if let Some(cursor) = cursor {
        if page.contains(&cursor) {
            return Some(cursor);
        }
    }
    page.first().copied()
}

/// Per-section scroller height for a section of `line_count` in restricted
/// mode: capped at [`paging::SECTION_MAX_HEIGHT_PX`]. Returns `None` when the
/// section should use the outer scroller.
#[must_use]
pub fn restricted_scroller_height(line_count: usize, restricted: bool) -> Option<usize> {
    restricted
        .then(|| paging::estimate_section_height(line_count).min(paging::SECTION_MAX_HEIGHT_PX))
}

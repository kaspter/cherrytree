//! Four-concept selection model, target adjudication and multi-node container
//! state (spec `multi-node-edit.md` §2, §3, §8, §9).
//!
//! The model is display-free and headless-testable: view instances are opaque
//! handles, and the GPUI assembly is wired behind the same fields later. It
//! never mutates the document; the tree selection side (T4.2) owns the
//! selection model and pushes a [`SelectionSnapshot`] here.

use std::collections::BTreeSet;

use ct_core::{Document, NodeId};
use ct_editor::SectionViewCache;

use super::paging::{self, clamp_page_start, is_restricted, page_label};
use super::sections::{SectionRecord, choose_resident, restricted_scroller_height};
use crate::tree::model::data_holder;

/// Snapshot pushed from the T4.2 tree selection model.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SelectionSnapshot {
    /// Current tree cursor (structure navigation target).
    pub cursor: Option<NodeId>,
    /// Selected ids in visible-row preorder.
    pub selected: Vec<NodeId>,
}

/// Action classes routed by the four-concept targeting rules (spec §2.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionKind {
    /// Text insertion / deletion / caret movement.
    TextEdit,
    /// Character / paragraph formatting.
    Format,
    /// Text clipboard copy / cut / paste.
    TextClipboard,
    /// Status bar / header readout.
    StatusBar,
    /// Embedded control (codebox / table / object) callback.
    EmbedControl,
    /// Single-target tree action: new child, property dialog, import parent.
    SingleTargetTree,
    /// Bulk tree action: delete / copy / share / sort / bookmark / inherit / date.
    BulkTree,
    /// Bulk read-only toggle (exception to the per-section readonly gate).
    ReadOnlyToggle,
    /// Bulk move (requires shared parent, spec §2.1.5).
    BulkMove,
}

/// Resolved action target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// Active editor section (focused section buffer).
    ActiveEditor,
    /// Tree cursor node, even when focus sits on another selected section.
    CursorNode,
    /// Selected roots (bulk actions; ancestor pruning already applied).
    SelectedRoots,
}

/// Presentation preferences propagated to every section on the page
/// (spec §9). View-layer consumption is deferred to the GPUI assembly.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresentationPrefs {
    /// Section title bar visibility.
    pub show_titles: bool,
    /// Title shows the ancestor path instead of the node name.
    pub title_is_path: bool,
    /// Line numbers on every section.
    pub show_line_numbers: bool,
    /// Scroll beyond the last line, applied to the last rendered section only.
    pub scroll_beyond_last_line: bool,
    /// Tab width (render-layer preference, propagated to all sections).
    pub tab_width: u8,
    /// Indent width (render-layer preference).
    pub indent_width: u8,
    /// Line height in pixels (render-layer preference).
    pub line_height: usize,
    /// Soft-wrap text in sections.
    pub wrap: bool,
}

impl Default for PresentationPrefs {
    fn default() -> Self {
        Self {
            show_titles: true,
            title_is_path: true,
            show_line_numbers: false,
            scroll_beyond_last_line: false,
            tab_width: 8,
            indent_width: 2,
            line_height: 24,
            wrap: true,
        }
    }
}

/// Multi-node container state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MultiNodeModel {
    active_editor: Option<NodeId>,
    cursor: Option<NodeId>,
    selected: Vec<NodeId>,
    roots: Vec<NodeId>,
    faulty: Vec<NodeId>,
    page_start: usize,
    active_section: Option<NodeId>,
    rebuilding: bool,
    generation: u64,
    sections: Vec<SectionRecord>,
    prefs: PresentationPrefs,
    restricted: bool,
}

impl MultiNodeModel {
    /// Build an empty container with the given presentation preferences.
    pub fn new(prefs: PresentationPrefs) -> Self {
        Self {
            active_editor: None,
            cursor: None,
            selected: Vec::new(),
            roots: Vec::new(),
            faulty: Vec::new(),
            page_start: 0,
            active_section: None,
            rebuilding: false,
            generation: 0,
            sections: Vec::new(),
            prefs,
            restricted: false,
        }
    }

    /// Current active editor node (text/format/clipboard/statusbar target).
    pub fn active_editor_node(&self) -> Option<NodeId> {
        self.active_editor
    }

    /// Current active section node (the focused record on the page).
    pub fn active_section_node(&self) -> Option<NodeId> {
        self.active_section
    }

    /// Tree cursor node (single-target tree action target).
    pub fn cursor_node(&self) -> Option<NodeId> {
        self.cursor
    }

    /// Full selected set in tree preorder, folded by data holder.
    pub fn selected_nodes(&self) -> &[NodeId] {
        &self.selected
    }

    /// Selected roots: selected nodes whose parent is not selected, folded by
    /// data holder (bulk action target).
    pub fn selected_roots(&self) -> &[NodeId] {
        &self.roots
    }

    /// Sections that could not be bound because their buffer is missing.
    pub fn faulty(&self) -> &[NodeId] {
        &self.faulty
    }

    /// Current page section records.
    pub fn sections(&self) -> &[SectionRecord] {
        &self.sections
    }

    /// Current presentation preferences.
    pub fn prefs(&self) -> &PresentationPrefs {
        &self.prefs
    }

    /// Whether the container is currently showing multiple sections.
    pub fn is_multi_node(&self) -> bool {
        self.selected.len() > 1
    }

    /// Whether restricted layout applies (§8: >25 sections or page height
    /// above the safe budget).
    pub fn is_restricted(&self) -> bool {
        self.restricted
    }

    /// Current page label (spec §8).
    pub fn page_label(&self) -> Option<String> {
        if self.selected.is_empty() {
            return None;
        }
        let end = self.page_start + self.sections.len();
        Some(page_label(self.page_start + 1, end, self.selected.len()))
    }

    /// Whether Prev is available on the current page.
    pub fn can_prev(&self) -> bool {
        self.page_start > 0
    }

    /// Whether Next is available on the current page.
    pub fn can_next(&self) -> bool {
        self.page_start + paging::PAGE_SIZE < self.selected.len()
    }

    /// Rebuild the container from a tree selection snapshot (§3).
    ///
    /// Selection signal comes from the full selected set change, not from cursor
    /// movement. A selection of zero or one node tears the multi-node layout
    /// back to the resident single editor.
    pub fn sync_selection(
        &mut self,
        doc: &Document,
        order: &[NodeId],
        snapshot: &SelectionSnapshot,
    ) {
        // The `rebuilding` guard is consulted by view-layer callback handlers
        // before they reach this entry; the owner's rebuild itself always
        // proceeds (spec §4.1).
        let previous_active = self.active_editor;
        self.cursor = snapshot.cursor;

        self.selected = dedup_holders(doc, order, &snapshot.selected);
        self.roots = prune_roots(doc, &self.selected);

        if self.selected.len() <= 1 {
            self.teardown();
            self.active_editor = self.selected.first().copied().or(self.cursor);
            self.active_section = self.active_editor;
            return;
        }

        self.page_start = clamp_page_start(self.page_start, self.selected.len());
        self.restricted = is_restricted(self.selected.len(), self.estimated_page_height());
        self.rebuild_page(doc, previous_active);
    }

    /// Focus a section already on the current page; invalid ids are ignored so
    /// a stale callback cannot move focus to a destroyed record.
    pub fn focus_section(&mut self, node_id: NodeId) {
        if self.sections.iter().any(|r| r.node_id == node_id) {
            self.active_section = Some(node_id);
            self.active_editor = Some(node_id);
        }
    }

    /// Move to the previous page, rebuilding the section records for it.
    pub fn prev_page(&mut self, doc: &Document) {
        if !self.can_prev() {
            return;
        }
        self.page_start = self.page_start.saturating_sub(paging::PAGE_SIZE);
        self.rebuild_page(doc, self.active_editor);
    }

    /// Move to the next page, rebuilding the section records for it.
    pub fn next_page(&mut self, doc: &Document) {
        if !self.can_next() {
            return;
        }
        self.page_start = self.page_start.saturating_add(paging::PAGE_SIZE);
        self.rebuild_page(doc, self.active_editor);
    }

    /// Resolve an action class to its target (§2.1 routing rules).
    #[must_use]
    pub fn target_for(&self, action: ActionKind) -> Target {
        match action {
            ActionKind::TextEdit
            | ActionKind::Format
            | ActionKind::TextClipboard
            | ActionKind::StatusBar
            | ActionKind::EmbedControl => Target::ActiveEditor,
            ActionKind::SingleTargetTree => Target::CursorNode,
            ActionKind::BulkTree | ActionKind::ReadOnlyToggle | ActionKind::BulkMove => {
                Target::SelectedRoots
            }
        }
    }

    /// Bulk read-only toggle (§2.1.4): every selected data holder receives the
    /// inverse of the cursor node's current read-only value.
    ///
    /// Returns `(targets, new_value)`.
    #[must_use]
    pub fn toggle_targets(&self, cursor_readonly: bool) -> (Vec<NodeId>, bool) {
        (self.roots.clone(), !cursor_readonly)
    }

    /// Bulk move gate (§2.1.5): all selected roots must share one parent.
    #[must_use]
    pub fn roots_share_parent(&self, doc: &Document) -> bool {
        SectionViewCache::roots_share_parent(&self.roots, doc)
    }

    /// Export target: selected roots only, in tree order (T5.12-18).
    #[must_use]
    pub fn export_roots(&self) -> Vec<NodeId> {
        self.roots.clone()
    }

    /// Export target: descendant subtree of each root, tree order, no repeats.
    #[must_use]
    pub fn export_subtree(&self, doc: &Document) -> Vec<NodeId> {
        let mut out = Vec::new();
        let mut seen = BTreeSet::new();
        for &root in &self.roots {
            collect_subtree(doc, root, &mut out, &mut seen);
        }
        out
    }

    /// Group the selected nodes by parent, preserving first appearance order
    /// (T5.12-15: sibling sort applies per parent group; other groups are
    /// untouched).
    #[must_use]
    pub fn group_by_parent(&self, doc: &Document) -> Vec<(Option<NodeId>, Vec<NodeId>)> {
        let mut groups: Vec<(Option<NodeId>, Vec<NodeId>)> = Vec::new();
        for &node_id in &self.selected {
            let parent = doc.tree.parent_of(node_id).ok();
            match groups.iter_mut().find(|(p, _)| *p == parent) {
                Some((_, members)) => members.push(node_id),
                None => groups.push((parent, vec![node_id])),
            }
        }
        groups
    }

    /// Replace presentation preferences and re-apply them to current records.
    pub fn apply_prefs(&mut self, prefs: PresentationPrefs, doc: &Document) {
        self.prefs = prefs;
        self.restricted = is_restricted(self.selected.len(), self.estimated_page_height());
        let restricted = self.restricted;
        let title_is_path = self.prefs.title_is_path;
        for record in &mut self.sections {
            record.title = if title_is_path {
                ancestor_chain(doc, record.node_id)
                    .iter()
                    .filter_map(|id| doc.node(*id).map(|e| e.data.name.clone()))
                    .collect::<Vec<_>>()
                    .join(" / ")
            } else {
                doc.node(record.node_id)
                    .map(|e| e.data.name.clone())
                    .unwrap_or_else(|| String::from("<missing>"))
            };
            let line_count = doc
                .node(record.node_id)
                .map(|e| e.content.blocks.len())
                .unwrap_or(0);
            record.scroller_height = restricted_scroller_height(line_count, restricted);
        }
        self.mark_last_section_pref();
    }

    /// Begin a guarded rebuild: callbacks arriving while `rebuilding` is set
    /// are ignored (§4.1).
    pub fn begin_update(&mut self) {
        self.rebuilding = true;
        self.generation = self.generation.wrapping_add(1);
    }

    /// End the guarded rebuild; old records are torn down per §4.4.
    pub fn end_update(&mut self) {
        self.teardown();
        self.rebuilding = false;
    }

    // ---- internal helpers -------------------------------------------------

    fn rebuild_page(&mut self, doc: &Document, previous_active: Option<NodeId>) {
        self.sections.clear();
        self.faulty.clear();

        let end = (self.page_start + paging::PAGE_SIZE).min(self.selected.len());
        let page: Vec<NodeId> = self.selected[self.page_start..end].to_vec();
        let resident = choose_resident(&page, previous_active, self.cursor);

        for &node_id in &page {
            let (title, readonly, scroller) = match doc.node(node_id) {
                Some(entry) => {
                    let readonly = entry.data.is_readonly;
                    let title = self.title_for(doc, node_id);
                    let line_count = self.line_count(doc, node_id);
                    let scroller = restricted_scroller_height(line_count, self.restricted);
                    (title, readonly, scroller)
                }
                None => {
                    self.faulty.push(node_id);
                    (String::from("<missing buffer>"), false, None)
                }
            };
            self.sections.push(SectionRecord::new(
                node_id,
                title,
                readonly,
                self.generation,
                scroller,
                false,
            ));
        }

        self.active_section = self
            .sections
            .iter()
            .find(|r| Some(r.node_id) == resident)
            .map(|r| r.node_id)
            .or(self.active_section);
        self.active_editor = self.active_section;
        self.mark_last_section_pref();
    }

    fn title_for(&self, doc: &Document, node_id: NodeId) -> String {
        if !self.prefs.title_is_path {
            return doc
                .node(node_id)
                .map(|e| e.data.name.clone())
                .unwrap_or_else(|| String::from("<missing>"));
        }
        let chain = ancestor_chain(doc, node_id);
        let names: Vec<String> = chain
            .iter()
            .filter_map(|id| doc.node(*id).map(|e| e.data.name.clone()))
            .collect();
        names.join(" / ")
    }

    fn line_count(&self, doc: &Document, node_id: NodeId) -> usize {
        doc.node(node_id)
            .map(|e| e.content.blocks.len())
            .unwrap_or(0)
    }

    fn estimated_page_height(&self) -> usize {
        self.selected.len().saturating_mul(self.prefs.line_height)
    }

    fn mark_last_section_pref(&mut self) {
        // Scroll-beyond-last-line applies to the last rendered section only (§9).
        let count = self.sections.len();
        let last_ble = self.prefs.scroll_beyond_last_line;
        let Some(last) = self.sections.last_mut() else {
            return;
        };
        last.scroll_beyond_last_line = last_ble;
        last.has_separator = count > 1;
    }

    fn teardown(&mut self) {
        self.sections.clear();
        self.faulty.clear();
        self.active_section = None;
        self.page_start = 0;
        self.restricted = false;
    }
}

/// Fold the selected list by data holder, keeping the first in tree order.
/// Ids absent from `order` keep their snapshot relative order after ordered ones.
fn dedup_holders(doc: &Document, order: &[NodeId], selected: &[NodeId]) -> Vec<NodeId> {
    let mut seen = BTreeSet::new();
    let mut out: Vec<NodeId> = selected
        .iter()
        .copied()
        .filter(|&id| seen.insert(data_holder(doc, id)))
        .collect();
    out.sort_by_key(|&id| {
        order
            .iter()
            .position(|candidate| *candidate == id)
            .unwrap_or(usize::MAX)
    });
    out
}

/// Prune selected ancestors: a selected node whose parent is also selected is
/// not a root; roots are folded by data holder.
fn prune_roots(doc: &Document, selected: &[NodeId]) -> Vec<NodeId> {
    let selected_set: BTreeSet<NodeId> = selected.iter().copied().collect();
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for &id in selected {
        let parent_selected = doc
            .tree
            .parent_of(id)
            .map(|p| selected_set.contains(&p))
            .unwrap_or(false);
        if parent_selected {
            continue;
        }
        let holder = data_holder(doc, id);
        if seen.insert(holder) {
            out.push(id);
        }
    }
    out
}

fn collect_subtree(
    doc: &Document,
    root: NodeId,
    out: &mut Vec<NodeId>,
    seen: &mut BTreeSet<NodeId>,
) {
    if !seen.insert(root) {
        return;
    }
    out.push(root);
    let Ok(children) = doc.tree.children_of(root) else {
        return;
    };
    for &child in children {
        collect_subtree(doc, child, out, seen);
    }
}

fn ancestor_chain(doc: &Document, node_id: NodeId) -> Vec<NodeId> {
    let mut chain = Vec::new();
    let mut cursor = match doc.tree.parent_of(node_id) {
        Ok(p) => p,
        Err(_) => return chain,
    };
    while !cursor.is_root() {
        chain.push(cursor);
        cursor = match doc.tree.parent_of(cursor) {
            Ok(p) => p,
            Err(_) => break,
        };
    }
    chain.reverse();
    chain.push(node_id);
    chain
}

//! Read-only mode model: header/tree markers, editability and batch-flip
//! semantics (spec §6).
//!
//! This module is display-free: it only computes flags and action gating from
//! [`NodeData`]. The actual lock icon / tree row icons are rendered by T4.2
//! (tree) and the window header (T4.4); both must read the same source so the
//! two sides never disagree (spec §3, §6.1).

use ct_core::NodeData;

/// Visibility flags for the auxiliary icons in the window header (spec §3).
///
/// * `readonly` — `ct_locked`, visible when `data.is_readonly`.
/// * `bookmarked` — `ct_pin`, visible when the node is in the bookmark set.
/// * `ghost` — `ct_ghost`, visible when the node (or its children) are excluded
///   from search.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct HeaderMarkers {
    pub readonly: bool,
    pub bookmarked: bool,
    pub ghost: bool,
}

impl HeaderMarkers {
    /// Compute the three flags from the node data, bookmark state and the
    /// search-exclusion bits.
    pub fn new(data: &NodeData, bookmarked: bool) -> Self {
        Self {
            readonly: data.is_readonly,
            bookmarked,
            ghost: data.exclude_me_from_search || data.exclude_children_from_search,
        }
    }
}

/// Whether the node is editable in its current state (spec §6.2).
///
/// A read-only node binds the editor to non-editable; all structural/text/
/// format/clipboard actions are gated by the command layer.
pub fn is_editable(data: &NodeData) -> bool {
    !data.is_readonly
}

/// Batch flip target for a multi-node read-only toggle (spec §6.3).
///
/// The whole selection flips to the inverse of the cursor node's current
/// read-only state: a read-only cursor makes every selected node writable, and
/// a writable cursor makes every selected node read-only.
pub fn batch_flip_target(cursor_readonly: bool) -> bool {
    !cursor_readonly
}

/// Action class used for read-only gating (spec §6.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ActionClass {
    /// Navigation: node selection, web/file/folder opener, anchor scroll.
    /// Allowed even when the active node is read-only (spec §5.4).
    Navigation,
    /// Editing: rename, tags/syntax/icon, subtree mutation, paste, format,
    /// insert object, link/anchor editing.
    Edit,
}

/// Map an upstream command id to its action class.
///
/// Unknown ids default to [`ActionClass::Edit`] so the command layer gates
/// conservatively; T4.5+ command wiring refines this table as more actions
/// land. Bookmark toggles are metadata mutations and are treated as Edit.
pub fn action_class(command_id: &str) -> ActionClass {
    match command_id {
        // Navigation / selection / opener.
        "reveal_node" | "open_weblink" | "open_file" | "open_folder" | "scroll_to_anchor"
        | "handle_bookmarks" => ActionClass::Navigation,
        // Bookmark toggle mutates document metadata.
        "node_bookmark" | "node_unbookmark" => ActionClass::Edit,
        _ => ActionClass::Edit,
    }
}

/// Decide whether an action of the given class may run, given whether the
/// active node is editable.
pub fn allows(editable: bool, class: ActionClass) -> bool {
    match class {
        ActionClass::Navigation => true,
        ActionClass::Edit => editable,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ct_core::NodeData;

    #[test]
    fn markers_reflect_flags() {
        let mut data = NodeData::new("n");
        data.is_readonly = true;
        data.exclude_me_from_search = true;
        let markers = HeaderMarkers::new(&data, true);
        assert!(markers.readonly);
        assert!(markers.bookmarked);
        assert!(markers.ghost);

        data.exclude_children_from_search = true;
        data.exclude_me_from_search = false;
        assert!(HeaderMarkers::new(&data, false).ghost);
    }

    #[test]
    fn editability_and_batch_flip() {
        let mut data = NodeData::new("n");
        assert!(is_editable(&data));
        data.is_readonly = true;
        assert!(!is_editable(&data));

        // Cursor read-only -> target writable; cursor writable -> target read-only.
        assert!(!batch_flip_target(true));
        assert!(batch_flip_target(false));
    }

    #[test]
    fn navigation_allowed_while_edit_gated() {
        assert!(allows(false, ActionClass::Navigation));
        assert!(!allows(false, ActionClass::Edit));
        assert!(allows(true, ActionClass::Edit));
        assert_eq!(action_class("open_weblink"), ActionClass::Navigation);
        assert_eq!(action_class("node_bookmark"), ActionClass::Edit);
        assert_eq!(action_class("rename_node"), ActionClass::Edit);
    }
}

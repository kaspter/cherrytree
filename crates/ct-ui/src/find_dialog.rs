//! Thin view-layer state for the find/replace dialog (spec §8.2).
//!
//! This module stays display-free: it projects the editor [`FindSession`] into
//! dialog state, maps T4.1 registry command ids to session actions, and maps
//! every [`FindError`] / [`SearchError`] branch to a shell [`UiMessage`]. The
//! actual GPUI panel composition (entry boxes, checkboxes, buttons) is deferred
//! to the shell wave once the editor view and T5.3 selection adapter land
//! (OBS-01 / OBS-05); no GPUI type is constructed here.

use ct_editor::{FindError, FindSession, Scope, SearchError, SearchOptions};

use crate::navigation::UiMessage;

/// Stable T4.1 registry command ids wired to the find/replace session
/// (spec §5). No new shortcut binding is registered here.
pub mod command_ids {
    /// `find_in_node` — Ctrl+F, find in selected node content.
    pub const OPEN_NODE: &str = "find_in_node";
    /// `find_in_allnodes` — Ctrl+Shift+F, find across multiple nodes.
    pub const OPEN_ALL: &str = "find_in_allnodes";
    /// `find_in_node_names` — Ctrl+T, find in node names and tags.
    pub const OPEN_NAMES: &str = "find_in_node_names";
    /// `find_iter_fw` — F3, next match.
    pub const NEXT: &str = "find_iter_fw";
    /// `find_iter_bw` — F4, previous match.
    pub const PREVIOUS: &str = "find_iter_bw";
    /// `replace_in_node` — Ctrl+H, replace in selected node content.
    pub const REPLACE_NODE: &str = "replace_in_node";
    /// `replace_in_allnodes` — Ctrl+Shift+H, replace across multiple nodes.
    pub const REPLACE_ALL: &str = "replace_in_allnodes";
    /// `replace_iter_fw` — F6, replace again.
    pub const REPLACE_AGAIN: &str = "replace_iter_fw";
    /// `toggle_show_allmatches_dlg` — Ctrl+Shift+A; reserved until the T4.1
    /// registry carries the stub (OBS-03).
    pub const SHOW_ALL_MATCHES: &str = "toggle_show_allmatches_dlg";
}

/// Session action a registered command maps to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FindAction {
    /// Open find restricted to the selected node and subtree.
    OpenInNode,
    /// Open find across the whole document.
    OpenInAllNodes,
    /// Open find over node names and tags.
    OpenInNodeNames,
    /// Locate the next match (F3).
    Next,
    /// Locate the previous match (F4).
    Previous,
    /// Open replace restricted to the selected node.
    ReplaceInNode,
    /// Open replace across the whole document.
    ReplaceInAllNodes,
    /// Replace the current match and advance (F6).
    ReplaceAgain,
    /// Toggle the all-matches dialog panel (reserved, OBS-03).
    ShowAllMatches,
}

/// Map a T4.1 registry command id to a find/replace action.
///
/// Returns `None` for ids that are not part of the find/replace group; the
/// reserved all-matches dialog id resolves only once the registry stub exists.
#[must_use]
pub fn action_for_command(id: &str) -> Option<FindAction> {
    match id {
        command_ids::OPEN_NODE => Some(FindAction::OpenInNode),
        command_ids::OPEN_ALL => Some(FindAction::OpenInAllNodes),
        command_ids::OPEN_NAMES => Some(FindAction::OpenInNodeNames),
        command_ids::NEXT => Some(FindAction::Next),
        command_ids::PREVIOUS => Some(FindAction::Previous),
        command_ids::REPLACE_NODE => Some(FindAction::ReplaceInNode),
        command_ids::REPLACE_ALL => Some(FindAction::ReplaceInAllNodes),
        command_ids::REPLACE_AGAIN => Some(FindAction::ReplaceAgain),
        command_ids::SHOW_ALL_MATCHES => Some(FindAction::ShowAllMatches),
        _ => None,
    }
}

/// Dialog projection of the editor session (spec §8.2).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FindDialogState {
    /// Search text currently shown in the query entry.
    pub query: String,
    /// Replacement text currently shown in the replacement entry.
    pub replacement: String,
    /// Engine option snapshot mirrored from the session.
    pub options: SearchOptions,
    /// Current search scope.
    pub scope: Scope,
    /// Number of matches in the current snapshot.
    pub match_count: usize,
    /// `current / total` label for the match counter (e.g. `"3 / 12"`).
    pub current_label: String,
}

impl FindDialogState {
    /// Project the current session into dialog state.
    #[must_use]
    pub fn from_session(session: &FindSession) -> Self {
        let total = session.matches.len();
        let current_label = match session.current {
            Some(index) if total > 0 => format!("{} / {}", index + 1, total),
            _ => format!("0 / {total}"),
        };
        Self {
            query: session.query.clone(),
            replacement: session.replacement.clone(),
            options: session.options.clone(),
            scope: session.scope,
            match_count: total,
            current_label,
        }
    }

    /// Whether the query entry may submit (empty query disables OK, aligned
    /// `ct_dialogs_find.cc:137`).
    #[must_use]
    pub fn can_submit(&self) -> bool {
        !self.query.trim().is_empty()
    }

    /// Whether the replace button may submit. Replacing requires the same
    /// non-empty query guard; the replacement entry itself may be empty.
    #[must_use]
    pub fn can_replace(&self) -> bool {
        self.can_submit()
    }
}

/// Map an editor find error to a shell-facing message. Every [`SearchError`]
/// branch has an explicit UI outlet (spec §2, §9); the layer never panics.
#[must_use]
pub fn find_error_message(err: &FindError) -> UiMessage {
    match err {
        FindError::Engine(engine) => match engine {
            SearchError::EmptyQuery => UiMessage::warning("The search query is empty.".to_owned()),
            SearchError::InvalidScopeRoot(id) => {
                UiMessage::error(format!("Node {} is not a valid search scope.", id.raw()))
            }
            SearchError::MatchNotFound => UiMessage::warning(
                "The match is no longer in the document; the find list was refreshed.".to_owned(),
            ),
            SearchError::RegexUnsupported => UiMessage::error(
                "Regular expression search is not supported in this version.".to_owned(),
            ),
            SearchError::DeferredOption(option) => UiMessage::error(format!(
                "Search option '{option}' is not supported in this version."
            )),
            SearchError::ReplaceUnsupported(field) => UiMessage::warning(format!(
                "Field {field:?} cannot be replaced in this version."
            )),
            SearchError::NodeReadOnly(id) => UiMessage::warning(format!(
                "Node {} is read-only; the match was skipped.",
                id.raw()
            )),
            SearchError::AnchorIndexOutOfRange(index) => {
                UiMessage::error(format!("Anchored object index {index} is out of range."))
            }
        },
        FindError::NoActiveDocument => UiMessage::warning("No document is open.".to_owned()),
        FindError::SessionExpired => {
            UiMessage::warning("The find list expired; search again.".to_owned())
        }
        FindError::ReadOnly => UiMessage::warning("The selected node is read-only.".to_owned()),
    }
}

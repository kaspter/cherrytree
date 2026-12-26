//! Search scope and comparison options (spec §2.2).

use ct_core::NodeId;

/// Which node fields and comparison rules apply to a search.
///
/// Defaults mirror upstream `CtSearchOptions` defaults
/// (`ct_types.h:407-433`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchOptions {
    /// Match the node title. Upstream checkbox "Node Name and Tags" covers both
    /// name and tags; v1 splits them into two independent toggles.
    pub match_name: bool,
    /// Match the node tags string.
    pub match_tags: bool,
    /// Match the node body text (blocks/spans plain text).
    pub match_content: bool,
    /// Case-insensitive comparison. Upstream default: false (`ct_types.h:419`).
    pub match_case: bool,
    /// Require a word boundary on both sides of the match. Upstream default: false.
    pub whole_word: bool,
    /// Require a word boundary on the left side only. Upstream default: false.
    pub start_word: bool,
    /// Ignore the `exclude_me_from_search` / `exclude_children_from_search`
    /// bitfields. Upstream default: false (`ct_types.h:422`).
    pub override_exclusions: bool,
    /// Restrict the search to this node and its subtree. `None` = whole document.
    /// Mirrors upstream "Only Selected Node and Subnodes".
    pub scope_root: Option<NodeId>,
    /// Allow replacement in link targets (persistent span links and image PNG
    /// links). Upstream default: false (`ct_types.h:432`).
    pub replace_in_link_targets: bool,
}

impl Default for SearchOptions {
    fn default() -> Self {
        Self {
            match_name: true,
            match_tags: true,
            match_content: true,
            match_case: false,
            whole_word: false,
            start_word: false,
            override_exclusions: false,
            scope_root: None,
            replace_in_link_targets: false,
        }
    }
}

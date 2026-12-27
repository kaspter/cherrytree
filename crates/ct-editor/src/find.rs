//! T5.11 find/replace session and orchestration (spec `find-replace-edit.md` v1.0).
//!
//! This module owns the editor-side find session: match snapshot, current match
//! position, iteration direction, scope and the replace-active flag. All match
//! semantics — field attribution, offsets, cross-span style, read-only skip,
//! shared-node resolution and replace accounting — are delegated to the
//! `ct-search` engine (spec §2); this layer never re-judges a match or second
//! filters the snapshot.
//!
//! Boundaries:
//! * No GPUI view, no transaction history: the T5.2 txn layer wraps each
//!   replace pass as one `Atomic` undo step (`[T5.2-ALIGN]`, spec §6.3).
//! * The bridge (`bridge.rs`) owns core ↔ rich mapping; this module works on
//!   the [`ct_core::Document`] and never constructs a gpui-rich document.
//! * Snapshot invalidation on document change, node switch, options change or
//!   `scope_root` change clears the match list and current index; the retained
//!   query, replacement and options survive invalidation (spec §3.1, FR-20).

use ct_core::Document;
use ct_search::{
    ReplaceReport, SearchError, SearchMatch, SearchOptions, find_matches, replace_all, replace_one,
};

/// Iteration direction (spec §3.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    /// Move to the next match (F3).
    Forward,
    /// Move to the previous match (F4).
    Backward,
}

/// Document scope of the session (spec §3.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    /// Restrict to the selected node and its subtree (`scope_root = Some`).
    SelectedNodeSubtree,
    /// Whole document (`scope_root = None`).
    WholeDocument,
}

/// Editor-side session state (spec §3.1 frozen model).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FindSession {
    /// Engine option snapshot; retained across invalidation.
    pub options: SearchOptions,
    /// Current search text; retained across invalidation.
    pub query: String,
    /// Replacement text; retained across invalidation.
    pub replacement: String,
    /// Most recent `find_matches` snapshot; empty when expired or unknown.
    pub matches: Vec<SearchMatch>,
    /// Index into [`Self::matches`]; `None` = not located.
    pub current: Option<usize>,
    /// Last iteration direction.
    pub direction: Direction,
    /// Current search scope.
    pub scope: Scope,
    /// Whether the session is inside the replace flow (aligned upstream
    /// `replace_subsequent`, spec §3.1).
    pub replace_active: bool,
}

impl Default for FindSession {
    fn default() -> Self {
        Self {
            options: SearchOptions::default(),
            query: String::new(),
            replacement: String::new(),
            matches: Vec::new(),
            current: None,
            direction: Direction::Forward,
            scope: Scope::WholeDocument,
            replace_active: false,
        }
    }
}

/// Editor-side errors. Engine errors are propagated unchanged so the UI layer
/// maps every [`SearchError`] branch to a message (spec §2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FindError {
    /// Error propagated from the `ct-search` engine.
    Engine(SearchError),
    /// No active document in the shell.
    NoActiveDocument,
    /// The match snapshot expired and must be recomputed before iterating or
    /// replacing.
    SessionExpired,
    /// The active node is read-only.
    ReadOnly,
}

impl std::fmt::Display for FindError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Engine(e) => write!(f, "find engine error: {e}"),
            Self::NoActiveDocument => write!(f, "no active document"),
            Self::SessionExpired => write!(f, "find session expired, recomputing"),
            Self::ReadOnly => write!(f, "node is read-only"),
        }
    }
}

impl std::error::Error for FindError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Engine(e) => Some(e),
            _ => None,
        }
    }
}

impl From<SearchError> for FindError {
    fn from(value: SearchError) -> Self {
        Self::Engine(value)
    }
}

/// Find controller: the session-facing orchestration over the current document
/// (spec §8.1). The document is supplied at call time by the T5.1 bridge /
/// T4.4 shell boundary (`[T5.1-ALIGN]`, `[T4.4-ALIGN]`); the controller does
/// not own the document or undo history.
pub trait FindController {
    /// Recompute the match snapshot against `doc`, positioning the first
    /// match (Forward) or last match (Backward). Returns the match count.
    fn open(
        &mut self,
        doc: &Document,
        scope: Scope,
        query: String,
        options: SearchOptions,
        direction: Direction,
    ) -> Result<usize, FindError>;

    /// Move to the next / previous match with wrap-around. Returns the new
    /// current index, or `None` when the snapshot has no matches.
    fn iterate(&mut self, doc: &Document, direction: Direction)
    -> Result<Option<usize>, FindError>;

    /// Replace the current match and advance to the next one. Read-only and
    /// non-replaceable fields are counted in the returned report and skipped
    /// without interrupting the pass (spec §3.3).
    fn replace_current(
        &mut self,
        doc: &mut Document,
        replacement: &str,
    ) -> Result<ReplaceReport, FindError>;

    /// Replace every match of the retained query; the snapshot is invalidated
    /// afterwards (spec §3.3).
    fn replace_all(
        &mut self,
        doc: &mut Document,
        replacement: &str,
    ) -> Result<ReplaceReport, FindError>;

    /// Borrow the session state.
    fn session(&self) -> &FindSession;

    /// Borrow the current match snapshot.
    fn matches(&self) -> &[SearchMatch];
}

/// Concrete editor find service wrapping a [`FindSession`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FindService {
    session: FindSession,
}

impl FindService {
    /// Build an empty service with default options and no snapshot.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Clear the match snapshot and current position; query, replacement and
    /// options are retained (spec §3.1).
    pub fn invalidate(&mut self) {
        self.session.matches.clear();
        self.session.current = None;
    }

    /// Mark the document content as changed: the snapshot is expired, but the
    /// retained options/query survive (FR-14, FR-20).
    pub fn note_document_changed(&mut self) {
        self.invalidate();
    }

    /// Mark the active node as switched: the snapshot is expired; the session
    /// options and last query stay in memory (FR-20).
    pub fn note_node_switched(&mut self) {
        self.invalidate();
    }

    /// Retain the replacement text outside the open/replace flow.
    pub fn set_replacement(&mut self, replacement: String) {
        self.session.replacement = replacement;
    }

    /// Replace retained options and invalidate the stale snapshot.
    pub fn update_options(&mut self, options: SearchOptions) {
        self.session.options = options;
        self.invalidate();
    }

    /// Current match, if located.
    #[must_use]
    pub fn current_match(&self) -> Option<&SearchMatch> {
        self.session
            .current
            .and_then(|i| self.session.matches.get(i))
    }

    /// Number of matches in the current snapshot.
    #[must_use]
    pub fn match_count(&self) -> usize {
        self.session.matches.len()
    }

    /// Recompute the snapshot from the retained query/options/scope.
    fn recompute(&mut self, doc: &Document) -> Result<usize, FindError> {
        if self.session.query.is_empty() {
            return Err(SearchError::EmptyQuery.into());
        }
        let mut options = self.session.options.clone();
        match self.session.scope {
            Scope::WholeDocument => options.scope_root = None,
            Scope::SelectedNodeSubtree => {
                // The selected node id arrives from the bridge; when absent the
                // engine treats the session as whole-document.
            }
        }
        let matches = find_matches(doc, &self.session.query, &options)?;
        self.session.options = options;
        let len = matches.len();
        self.session.current = match (self.session.direction, len) {
            (Direction::Forward, 1..) => Some(0),
            (Direction::Backward, 1..) => Some(len - 1),
            _ => None,
        };
        self.session.matches = matches;
        Ok(len)
    }

    /// Advance the current index within the snapshot with wrap-around.
    fn advance(&mut self, len: usize, direction: Direction) {
        let old = self.session.current.unwrap_or(0);
        let next = match direction {
            Direction::Forward => (old + 1) % len,
            Direction::Backward => (old + len - 1) % len,
        };
        self.session.current = Some(next);
    }
}

impl FindController for FindService {
    fn open(
        &mut self,
        doc: &Document,
        scope: Scope,
        query: String,
        options: SearchOptions,
        direction: Direction,
    ) -> Result<usize, FindError> {
        if query.is_empty() {
            return Err(SearchError::EmptyQuery.into());
        }
        self.session.query = query;
        self.session.scope = scope;
        self.session.options = options;
        self.session.direction = direction;
        self.session.replace_active = false;
        self.recompute(doc)
    }

    fn iterate(
        &mut self,
        doc: &Document,
        direction: Direction,
    ) -> Result<Option<usize>, FindError> {
        self.session.direction = direction;
        if self.session.query.is_empty() {
            return Err(SearchError::EmptyQuery.into());
        }
        if self.session.matches.is_empty() {
            self.recompute(doc)?;
        }
        let len = self.session.matches.len();
        if len == 0 {
            return Ok(None);
        }
        self.advance(len, direction);
        Ok(self.session.current)
    }

    fn replace_current(
        &mut self,
        doc: &mut Document,
        replacement: &str,
    ) -> Result<ReplaceReport, FindError> {
        if self.session.query.is_empty() {
            return Err(SearchError::EmptyQuery.into());
        }
        if self.session.matches.is_empty() {
            self.recompute(doc)?;
        }
        let Some(current) = self.session.current else {
            return Err(FindError::SessionExpired);
        };
        let Some(target) = self.session.matches.get(current).cloned() else {
            self.invalidate();
            self.recompute(doc)?;
            return Ok(ReplaceReport::default());
        };

        match replace_one(
            doc,
            &self.session.query,
            replacement,
            &target,
            &self.session.options,
        ) {
            Ok(report) => {
                self.session.replace_active = true;
                let old = current;
                self.invalidate();
                if self.recompute(doc).is_err() {
                    // Recompute against the mutated document failed; the empty
                    // snapshot stays expired rather than holding stale offsets.
                    return Ok(report);
                }
                let fresh = self.session.matches.len();
                self.session.current = fresh.checked_sub(1).map(|last| old.min(last));
                Ok(report)
            }
            Err(SearchError::NodeReadOnly(_)) => {
                let report = ReplaceReport {
                    replaced: 0,
                    skipped_readonly: 1,
                    skipped_unsupported: 0,
                };
                if !self.session.matches.is_empty() {
                    self.advance(self.session.matches.len(), self.session.direction);
                }
                Ok(report)
            }
            Err(SearchError::ReplaceUnsupported(_)) => {
                let report = ReplaceReport {
                    replaced: 0,
                    skipped_readonly: 0,
                    skipped_unsupported: 1,
                };
                if !self.session.matches.is_empty() {
                    self.advance(self.session.matches.len(), self.session.direction);
                }
                Ok(report)
            }
            Err(SearchError::MatchNotFound) => {
                self.invalidate();
                self.recompute(doc)?;
                Ok(ReplaceReport::default())
            }
            Err(other) => Err(FindError::Engine(other)),
        }
    }

    fn replace_all(
        &mut self,
        doc: &mut Document,
        replacement: &str,
    ) -> Result<ReplaceReport, FindError> {
        if self.session.query.is_empty() {
            return Err(SearchError::EmptyQuery.into());
        }
        let report = replace_all(doc, &self.session.query, replacement, &self.session.options)?;
        self.session.replace_active = true;
        self.invalidate();
        Ok(report)
    }

    fn session(&self) -> &FindSession {
        &self.session
    }

    fn matches(&self) -> &[SearchMatch] {
        &self.session.matches
    }
}

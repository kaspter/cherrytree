//! Document / window lifecycle state machine (display-free).
//!
//! This module models the single active document in the main window and its
//! relation to disk, mirroring the upstream `CtMainWin` dirty/close semantics
//! without touching any GPUI or storage type. It is pure Rust and is covered
//! by headless unit tests.
//!
//! Upstream references:
//! - `ct_main_win_file.cc:168` `get_file_save_needed()`: save is needed when
//!   the document carries unsaved changes (`_fileSaveNeeded`) or the active
//!   buffer is modified.
//! - `ct_main_win_file.cc:29-102` `window_title()`: a `"*"` prefix marks a
//!   save-needed document before the document name.
//! - `ct_main_win_file.cc:331` `file_save_ask_user()`: closing an unsaved
//!   document asks the user Yes / No / Cancel; the confirmation dialog itself
//!   is an M11 deliverable, this module only records the pending state and the
//!   re-entrant decision hook.
//!
//! The M8 wave ships a read-only shell: there is no editing bridge yet, so the
//! dirty transition is driven through the [`DocumentLifecycle::mark_modified`]
//! hook (which the future editing view will call). Menu/toolbar/shortcut
//! triggers are wired by T8.6; the state transitions themselves are finalized
//! here.

use std::path::{Path, PathBuf};

/// Lifecycle of the active document in the main window.
///
/// The four states match the T8.1 task card: no document, opened (clean),
/// modified (dirty), and save pending confirmation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocState {
    /// No document is loaded (empty shell).
    Empty,
    /// A document is loaded and matches the on-disk file (clean).
    Opened,
    /// A document is loaded with unsaved changes (dirty; save needed).
    Dirty,
    /// A close / open / quit was requested while dirty; awaiting the user's
    /// Yes / No / Cancel decision. The confirmation dialog is M11.
    PendingConfirmation,
}

/// Outcome of a close request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseOutcome {
    /// The document can be closed now (no pending confirmation).
    AllowedToClose,
    /// The document is dirty and a save confirmation is required first.
    NeedsConfirmation,
}

/// User decision recorded while a dirty document is pending confirmation.
///
/// The variants map to the upstream `CtYesNoCancel` exit save dialog:
/// Yes → save then close, No → discard then close, Cancel → abort the close.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseDecision {
    /// Save the unsaved changes, then close (upstream Yes).
    SaveAndClose,
    /// Discard the unsaved changes, then close (upstream No).
    DiscardAndClose,
    /// Cancel the close; keep the document open (upstream Cancel).
    Cancel,
}

/// Lifecycle of the active document: current state, on-disk path and dirty
/// derivation.
///
/// This is a plain value type; the GPUI shell owns one instance and feeds the
/// lifecycle transitions from its programmatic entry hooks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentLifecycle {
    state: DocState,
    /// On-disk path of the active document, when it has ever been saved or
    /// opened from a file. A fresh new document has no path.
    path: Option<PathBuf>,
}

impl Default for DocumentLifecycle {
    fn default() -> Self {
        Self::new_empty()
    }
}

impl DocumentLifecycle {
    /// Construct an empty lifecycle (no document).
    pub fn new_empty() -> Self {
        Self {
            state: DocState::Empty,
            path: None,
        }
    }

    /// Construct a lifecycle for a fresh, unsaved new document with no path.
    ///
    /// A brand-new document starts clean, matching upstream: it becomes dirty
    /// only once an edit marks the buffer modified.
    pub fn new_document() -> Self {
        Self {
            state: DocState::Opened,
            path: None,
        }
    }

    /// Construct a lifecycle for a document opened from `path` (clean).
    pub fn opened(path: PathBuf) -> Self {
        Self {
            state: DocState::Opened,
            path: Some(path),
        }
    }

    /// Current lifecycle state.
    pub fn state(&self) -> DocState {
        self.state
    }

    /// On-disk path of the active document, if any.
    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    /// Whether the lifecycle holds no document.
    pub fn is_empty(&self) -> bool {
        self.state == DocState::Empty
    }

    /// Whether a save is needed, aligned to upstream `get_file_save_needed`.
    ///
    /// The document is dirty when it carries unsaved changes; the pending
    /// confirmation state still represents an unsaved document.
    pub fn save_needed(&self) -> bool {
        matches!(self.state, DocState::Dirty | DocState::PendingConfirmation)
    }

    /// Whether the shell is waiting on a close/open/quit confirmation.
    pub fn is_pending_confirmation(&self) -> bool {
        self.state == DocState::PendingConfirmation
    }

    /// Window title prefix: `"*"` when a save is needed, otherwise `""`.
    ///
    /// Aligned to upstream `window_title_update`, which prepends `"*"` whenever
    /// the document is save-needed.
    pub fn title_prefix(&self) -> &'static str {
        if self.save_needed() { "*" } else { "" }
    }

    /// Mark the active document as modified (dirty).
    ///
    /// Only an open document can become dirty; an empty document or a lifecycle
    /// already pending confirmation is left unchanged. Returns whether the
    /// document is save-needed after the transition.
    pub fn mark_modified(&mut self) -> bool {
        match self.state {
            DocState::Opened | DocState::Dirty => self.state = DocState::Dirty,
            DocState::Empty | DocState::PendingConfirmation => {}
        }
        self.save_needed()
    }

    /// Record that the active document has been persisted to `path`.
    ///
    /// Clears the dirty state and keeps the persisted path. A pending-confirmation
    /// transition that was followed by a save also returns to the open state.
    /// An empty lifecycle stays empty.
    pub fn record_saved(&mut self, path: Option<PathBuf>) {
        match self.state {
            DocState::Opened | DocState::Dirty | DocState::PendingConfirmation => {
                self.state = DocState::Opened;
                self.path = path.or(self.path.take());
            }
            DocState::Empty => {}
        }
    }

    /// Request to close the active document.
    ///
    /// A clean or empty document may close immediately. A dirty document
    /// moves to [`DocState::PendingConfirmation`] and reports
    /// [`CloseOutcome::NeedsConfirmation`]; the actual dialog is M11.
    pub fn request_close(&mut self) -> CloseOutcome {
        match self.state {
            DocState::Empty | DocState::Opened => CloseOutcome::AllowedToClose,
            DocState::Dirty => {
                self.state = DocState::PendingConfirmation;
                CloseOutcome::NeedsConfirmation
            }
            DocState::PendingConfirmation => CloseOutcome::NeedsConfirmation,
        }
    }

    /// Resolve a pending confirmation with the user's `decision`.
    ///
    /// * [`CloseDecision::SaveAndClose`] / [`CloseDecision::DiscardAndClose`]
    ///   close the document and return to the empty lifecycle. The caller is
    ///   responsible for performing the save before `SaveAndClose` when the
    ///   document has a path.
    /// * [`CloseDecision::Cancel`] reverts to the dirty state and keeps the
    ///   document open.
    ///
    /// Resolving a lifecycle that was not pending confirmation returns
    /// [`CloseOutcome::AllowedToClose`] without changing state.
    pub fn resolve_close(&mut self, decision: CloseDecision) -> CloseOutcome {
        match self.state {
            DocState::PendingConfirmation => match decision {
                CloseDecision::SaveAndClose | CloseDecision::DiscardAndClose => {
                    self.state = DocState::Empty;
                    self.path = None;
                    CloseOutcome::AllowedToClose
                }
                CloseDecision::Cancel => {
                    self.state = DocState::Dirty;
                    CloseOutcome::AllowedToClose
                }
            },
            DocState::Empty | DocState::Opened | DocState::Dirty => CloseOutcome::AllowedToClose,
        }
    }

    /// Reset the lifecycle to empty, discarding the current document reference.
    ///
    /// Used after a confirmed close and by the runtime open flow to release
    /// the previous document before attaching the next one.
    pub fn close(&mut self) {
        self.state = DocState::Empty;
        self.path = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_is_clean_and_not_save_needed() {
        let life = DocumentLifecycle::new_empty();
        assert_eq!(life.state(), DocState::Empty);
        assert!(life.is_empty());
        assert!(!life.save_needed());
        assert_eq!(life.title_prefix(), "");
        assert!(life.path().is_none());
    }

    #[test]
    fn new_document_starts_clean_without_path() {
        let life = DocumentLifecycle::new_document();
        assert_eq!(life.state(), DocState::Opened);
        assert!(!life.is_empty());
        assert!(!life.save_needed());
        assert!(life.path().is_none());
    }

    #[test]
    fn opened_from_file_is_clean_keeps_path() {
        let life = DocumentLifecycle::opened(PathBuf::from("/tmp/doc.ctb"));
        assert_eq!(life.state(), DocState::Opened);
        assert_eq!(life.path(), Some(Path::new("/tmp/doc.ctb")));
        assert!(!life.save_needed());
        assert_eq!(life.title_prefix(), "");
    }

    #[test]
    fn mark_modified_moves_to_dirty_and_prefixes_star() {
        let mut life = DocumentLifecycle::opened(PathBuf::from("/tmp/doc.ctb"));
        assert!(life.mark_modified());
        assert_eq!(life.state(), DocState::Dirty);
        assert!(life.save_needed());
        assert_eq!(life.title_prefix(), "*");
        // Repeated modification stays dirty.
        assert!(life.mark_modified());
        assert_eq!(life.state(), DocState::Dirty);
    }

    #[test]
    fn mark_modified_is_noop_when_empty() {
        let mut life = DocumentLifecycle::new_empty();
        assert!(!life.mark_modified());
        assert_eq!(life.state(), DocState::Empty);
    }

    #[test]
    fn record_saved_clears_dirty_and_keeps_path() {
        let mut life = DocumentLifecycle::opened(PathBuf::from("/tmp/doc.ctb"));
        life.mark_modified();
        life.record_saved(Some(PathBuf::from("/tmp/doc.ctb")));
        assert_eq!(life.state(), DocState::Opened);
        assert!(!life.save_needed());
        assert_eq!(life.title_prefix(), "");
        assert_eq!(life.path(), Some(Path::new("/tmp/doc.ctb")));
    }

    #[test]
    fn clean_document_closes_immediately() {
        let mut life = DocumentLifecycle::opened(PathBuf::from("/tmp/doc.ctb"));
        assert_eq!(life.request_close(), CloseOutcome::AllowedToClose);
        assert_eq!(life.state(), DocState::Opened);
    }

    #[test]
    fn dirty_close_enters_pending_confirmation() {
        let mut life = DocumentLifecycle::opened(PathBuf::from("/tmp/doc.ctb"));
        life.mark_modified();
        assert_eq!(life.request_close(), CloseOutcome::NeedsConfirmation);
        assert_eq!(life.state(), DocState::PendingConfirmation);
    }

    #[test]
    fn cancel_pending_close_reverts_to_dirty() {
        let mut life = DocumentLifecycle::opened(PathBuf::from("/tmp/doc.ctb"));
        life.mark_modified();
        life.request_close();
        assert_eq!(
            life.resolve_close(CloseDecision::Cancel),
            CloseOutcome::AllowedToClose
        );
        assert_eq!(life.state(), DocState::Dirty);
        assert!(life.save_needed());
    }

    #[test]
    fn save_and_close_empty_the_lifecycle() {
        let mut life = DocumentLifecycle::opened(PathBuf::from("/tmp/doc.ctb"));
        life.mark_modified();
        life.request_close();
        assert_eq!(
            life.resolve_close(CloseDecision::SaveAndClose),
            CloseOutcome::AllowedToClose
        );
        assert!(life.is_empty());
        assert!(life.path().is_none());
    }

    #[test]
    fn discard_and_close_empty_the_lifecycle() {
        let mut life = DocumentLifecycle::opened(PathBuf::from("/tmp/doc.ctb"));
        life.mark_modified();
        life.request_close();
        assert_eq!(
            life.resolve_close(CloseDecision::DiscardAndClose),
            CloseOutcome::AllowedToClose
        );
        assert!(life.is_empty());
    }

    #[test]
    fn full_open_dirty_save_close_walkthrough() {
        // Empty -> open -> dirty -> save -> clean -> close.
        let mut life = DocumentLifecycle::opened(PathBuf::from("/tmp/walk.ctb"));
        assert_eq!(life.request_close(), CloseOutcome::AllowedToClose);

        life.mark_modified();
        assert_eq!(life.request_close(), CloseOutcome::NeedsConfirmation);
        life.resolve_close(CloseDecision::Cancel);

        life.record_saved(Some(PathBuf::from("/tmp/walk.ctb")));
        assert_eq!(life.request_close(), CloseOutcome::AllowedToClose);
        life.close();
        assert!(life.is_empty());
    }
}

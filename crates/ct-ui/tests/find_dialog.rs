//! T5.11 thin view-layer matrix: dialog projection, command mapping and error
//! outlets (spec §8.2, §9 FR-22).

#![forbid(unsafe_code)]

use ct_core::NodeId;
use ct_editor::{
    Direction, FindError, FindSession, MatchField, MatchLocation, Scope, SearchError, SearchMatch,
    SearchOptions,
};
use ct_ui::commands::CommandRegistry;
use ct_ui::find_dialog::{
    FindAction, FindDialogState, action_for_command, command_ids, find_error_message,
};
use ct_ui::navigation::MessageKind;

fn match_at(node: NodeId, text: &str, start: usize, end: usize) -> SearchMatch {
    SearchMatch {
        node_id: node,
        field: MatchField::Content,
        start,
        end,
        matched_text: text.to_owned(),
        location: MatchLocation::Content {
            block: 0,
            span: 0,
            span_start: start,
        },
        line: Some(1),
    }
}

fn sample_session(current: Option<usize>) -> FindSession {
    let matches = vec![
        match_at(NodeId::new(1), "alpha", 0, 5),
        match_at(NodeId::new(1), "alpha", 8, 13),
        match_at(NodeId::new(2), "alpha", 3, 8),
    ];
    FindSession {
        options: SearchOptions::default(),
        query: "alpha".to_owned(),
        replacement: "beta".to_owned(),
        matches,
        current,
        direction: Direction::Forward,
        scope: Scope::WholeDocument,
        replace_active: false,
    }
}

// FR-22: every find/replace registry id maps to a session action and exists in
// the T4.1 builtin registry; no new binding is introduced.
#[test]
fn fr22_command_ids_map_to_actions_and_exist_in_registry() {
    let registry = CommandRegistry::builtin().expect("builtin registry");

    let mapped = [
        (command_ids::OPEN_NODE, FindAction::OpenInNode),
        (command_ids::OPEN_ALL, FindAction::OpenInAllNodes),
        (command_ids::OPEN_NAMES, FindAction::OpenInNodeNames),
        (command_ids::NEXT, FindAction::Next),
        (command_ids::PREVIOUS, FindAction::Previous),
        (command_ids::REPLACE_NODE, FindAction::ReplaceInNode),
        (command_ids::REPLACE_ALL, FindAction::ReplaceInAllNodes),
        (command_ids::REPLACE_AGAIN, FindAction::ReplaceAgain),
    ];
    for (id, action) in mapped {
        assert_eq!(action_for_command(id), Some(action), "id {id}");
        assert!(registry.by_id(id).is_some(), "registry missing {id}");
    }

    assert_eq!(action_for_command("ct_save"), None);
    assert_eq!(action_for_command("unknown_command"), None);
}

// Dialog projection renders the `current / total` label and mirrors the
// retained query, replacement and scope.
#[test]
fn dialog_state_projects_session_label() {
    let session = sample_session(Some(1));
    let state = FindDialogState::from_session(&session);
    assert_eq!(state.match_count, 3);
    assert_eq!(state.current_label, "2 / 3");
    assert_eq!(state.query, "alpha");
    assert_eq!(state.replacement, "beta");
    assert_eq!(state.scope, Scope::WholeDocument);
    assert!(state.can_submit());
    assert!(state.can_replace());
}

#[test]
fn dialog_state_empty_snapshot_label_and_guard() {
    let mut session = sample_session(None);
    session.matches.clear();
    session.query = String::new();

    let state = FindDialogState::from_session(&session);
    assert_eq!(state.match_count, 0);
    assert_eq!(state.current_label, "0 / 0");
    assert!(!state.can_submit());
    assert!(!state.can_replace());
}

// Every engine error branch has a non-empty UI outlet.
#[test]
fn every_engine_error_branch_has_message() {
    let cases = [
        FindError::Engine(SearchError::EmptyQuery),
        FindError::Engine(SearchError::InvalidScopeRoot(NodeId::new(9))),
        FindError::Engine(SearchError::MatchNotFound),
        FindError::Engine(SearchError::RegexUnsupported),
        FindError::Engine(SearchError::DeferredOption("accent_insensitive")),
        FindError::Engine(SearchError::ReplaceUnsupported(MatchField::Tags)),
        FindError::Engine(SearchError::NodeReadOnly(NodeId::new(7))),
        FindError::Engine(SearchError::AnchorIndexOutOfRange(3)),
        FindError::NoActiveDocument,
        FindError::SessionExpired,
        FindError::ReadOnly,
    ];
    for err in cases {
        let msg = find_error_message(&err);
        assert!(!msg.text.is_empty(), "empty message for {err:?}");
    }
}

// Read-only and unsupported-field skips surface as warnings, fatal engine
// failures as errors.
#[test]
fn error_severity_matches_engine_branch() {
    let ro = find_error_message(&FindError::Engine(SearchError::NodeReadOnly(NodeId::new(
        7,
    ))));
    assert_eq!(ro.kind, MessageKind::Warning);

    let unsupported = find_error_message(&FindError::Engine(SearchError::ReplaceUnsupported(
        MatchField::EmbeddedFileName,
    )));
    assert_eq!(unsupported.kind, MessageKind::Warning);

    let regex = find_error_message(&FindError::Engine(SearchError::RegexUnsupported));
    assert_eq!(regex.kind, MessageKind::Error);

    let no_doc = find_error_message(&FindError::NoActiveDocument);
    assert_eq!(no_doc.kind, MessageKind::Warning);
}

// The reserved all-matches dialog id is kept for the later panel but does not
// claim a registered shortcut in v1 (OBS-03).
#[test]
fn all_matches_dialog_reserved_without_registry_binding() {
    let registry = CommandRegistry::builtin().expect("builtin registry");
    assert!(registry.by_id(command_ids::SHOW_ALL_MATCHES).is_none());
    assert_eq!(
        action_for_command(command_ids::SHOW_ALL_MATCHES),
        Some(FindAction::ShowAllMatches)
    );
}

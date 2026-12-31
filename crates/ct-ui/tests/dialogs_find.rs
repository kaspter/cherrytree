//! T11.5 headless assertions for the modal find/replace dialog, the all-matches
//! list and the no-matches notice.
//!
//! Exercises the display-free state machines: mode / scope / option toggles,
//! empty-query guards, action mapping, Enter / Escape / F3 / F4 / F6 keys,
//! counter projection and the all-matches filter / navigation / jump result.
//! The GPUI views are constructed here without a window; real interaction and
//! screenshots are collected by the T11.7 Xvfb run.
//!
//! `lib.rs` does not register `dialogs::find_dialogs` yet (write-domain:
//! T11.7 wires the module declaration); the module is included by path below,
//! and the local shim modules re-export the public `ct-ui` items the state
//! layer references.

#![forbid(unsafe_code)]

#[path = "../src/dialogs/find_dialogs.rs"]
mod find_dialogs;

pub(crate) mod dialogs {
    pub(crate) mod frame {
        pub(crate) use ct_ui::dialogs::frame::*;
    }
    pub(crate) mod message {
        pub(crate) use ct_ui::dialogs::message::*;
    }
}
pub(crate) mod find_bar {
    pub(crate) use ct_ui::find_bar::*;
}
pub(crate) mod navigation {
    pub(crate) use ct_ui::navigation::*;
}
pub(crate) mod i18n {
    pub(crate) use ct_ui::i18n::I18n;
}
pub(crate) mod theme {
    pub(crate) use ct_ui::theme::{Color, ShellColors};
}

use ct_core::NodeId;
use ct_editor::{MatchField, MatchLocation, SearchMatch};
use ct_ui::i18n::{I18n, StdEnv};
use ct_ui::theme::ShellColors;
use find_bar::{FindBarMode, FindBarStatus, FindScope};
use find_dialogs::{
    AllMatchesOutcome, AllMatchesState, FindDialog, FindDialogAction, FindDialogOutcome,
    FindDialogState, MatchEntry, NoMatchesDialog, NoMatchesState,
};

fn i18n() -> I18n {
    I18n::new(None, &StdEnv).expect("i18n catalog resolves")
}

fn colors() -> ShellColors {
    ShellColors::default()
}

fn key(name: &str) -> crate::dialogs::frame::DialogKey {
    crate::dialogs::frame::DialogKey::new(name, None)
}

fn match_at(node: i64, text: &str, line: u32) -> SearchMatch {
    SearchMatch {
        node_id: NodeId::new(node),
        field: MatchField::Content,
        start: 0,
        end: text.len(),
        matched_text: text.to_owned(),
        location: MatchLocation::Content {
            block: 0,
            span: 0,
            span_start: 0,
        },
        line: Some(line),
    }
}

// ---------------------------------------------------------------------------
// Find dialog state
// ---------------------------------------------------------------------------

#[test]
fn default_state_is_find_node_with_empty_query() {
    let state = FindDialogState::new(FindBarMode::Find, FindScope::Node);
    assert_eq!(state.mode(), FindBarMode::Find);
    assert_eq!(state.scope(), FindScope::Node);
    assert!(!state.can_submit());
    assert!(!state.can_replace());
    assert!(!state.is_no_matches());
}

#[test]
fn non_empty_query_enables_submit() {
    let mut state = FindDialogState::new(FindBarMode::Find, FindScope::Node);
    state.set_query("alpha");
    assert!(state.can_submit());
    assert!(state.can_replace());
}

#[test]
fn find_next_dispatched_with_query() {
    let mut state = FindDialogState::new(FindBarMode::Find, FindScope::Node);
    state.set_query("alpha");
    let action = state.request(FindDialogAction::FindNext);
    assert_eq!(action, Some(FindDialogAction::FindNext));
    match state.outcome() {
        Some(FindDialogOutcome::Dispatched(FindDialogAction::FindNext)) => {}
        other => panic!("expected dispatched FindNext, got {other:?}"),
    }
}

#[test]
fn empty_query_rejects_find_and_replace_but_not_close() {
    let mut state = FindDialogState::new(FindBarMode::Replace, FindScope::AllNodes);
    assert_eq!(state.request(FindDialogAction::FindNext), None);
    assert_eq!(state.request(FindDialogAction::FindPrev), None);
    assert_eq!(state.request(FindDialogAction::FindAll), None);
    assert_eq!(state.request(FindDialogAction::Replace), None);
    assert_eq!(state.request(FindDialogAction::ReplaceAll), None);
    assert_eq!(state.request(FindDialogAction::ReplaceAgain), None);
    assert_eq!(
        state.request(FindDialogAction::Close),
        Some(FindDialogAction::Close)
    );
    assert!(matches!(state.outcome(), Some(FindDialogOutcome::Closed)));
}

#[test]
fn replace_mode_dispatches_replace_and_replace_all() {
    let mut state = FindDialogState::new(FindBarMode::Replace, FindScope::Node);
    state.set_query("alpha");
    state.set_replacement("beta");
    assert_eq!(
        state.request(FindDialogAction::Replace),
        Some(FindDialogAction::Replace)
    );
    assert_eq!(
        state.request(FindDialogAction::ReplaceAll),
        Some(FindDialogAction::ReplaceAll)
    );
    assert_eq!(
        state.request(FindDialogAction::ReplaceAgain),
        Some(FindDialogAction::ReplaceAgain)
    );
}

#[test]
fn option_toggles_flip_flags() {
    let mut state = FindDialogState::new(FindBarMode::Find, FindScope::Node);
    state.toggle_case();
    state.toggle_whole_word();
    state.toggle_start_word();
    state.toggle_override_exclusions();
    let options = state.options();
    assert!(options.match_case);
    assert!(options.whole_word);
    assert!(options.start_word);
    assert!(options.override_exclusions);
    assert!(!options.replace_in_link_targets);

    state.toggle_replace_in_links();
    assert!(state.options().replace_in_link_targets);
}

#[test]
fn enter_finds_next_in_find_mode_replaces_in_replace_mode() {
    let mut find = FindDialogState::new(FindBarMode::Find, FindScope::Node);
    find.set_query("alpha");
    let outcome = find.apply_key(&key("enter"));
    match outcome {
        Some(FindDialogOutcome::Dispatched(FindDialogAction::FindNext)) => {}
        other => panic!("expected FindNext, got {other:?}"),
    }

    let mut replace = FindDialogState::new(FindBarMode::Replace, FindScope::Node);
    replace.set_query("alpha");
    let outcome = replace.apply_key(&key("enter"));
    match outcome {
        Some(FindDialogOutcome::Dispatched(FindDialogAction::Replace)) => {}
        other => panic!("expected Replace, got {other:?}"),
    }
}

#[test]
fn escape_closes_and_function_keys_map_to_actions() {
    let mut state = FindDialogState::new(FindBarMode::Find, FindScope::Node);
    state.set_query("alpha");

    let outcome = state.apply_key(&key("escape"));
    assert!(matches!(outcome, Some(FindDialogOutcome::Closed)));

    let mut f3 = FindDialogState::new(FindBarMode::Find, FindScope::Node);
    f3.set_query("alpha");
    let outcome = f3.apply_key(&key("f3"));
    assert!(matches!(
        outcome,
        Some(FindDialogOutcome::Dispatched(FindDialogAction::FindNext))
    ));

    let mut f4 = FindDialogState::new(FindBarMode::Find, FindScope::Node);
    f4.set_query("alpha");
    let outcome = f4.apply_key(&key("f4"));
    assert!(matches!(
        outcome,
        Some(FindDialogOutcome::Dispatched(FindDialogAction::FindPrev))
    ));

    let mut f6 = FindDialogState::new(FindBarMode::Replace, FindScope::Node);
    f6.set_query("alpha");
    let outcome = f6.apply_key(&key("f6"));
    assert!(matches!(
        outcome,
        Some(FindDialogOutcome::Dispatched(
            FindDialogAction::ReplaceAgain
        ))
    ));
}

#[test]
fn typed_characters_and_backspace_edit_focused_entry() {
    let mut state = FindDialogState::new(FindBarMode::Replace, FindScope::Node);
    state.insert_char('a');
    state.insert_char('b');
    assert_eq!(state.query(), "ab");
    state.backspace();
    assert_eq!(state.query(), "a");

    state.switch_focus();
    state.insert_char('x');
    assert_eq!(state.replacement(), "x");
}

#[test]
fn tab_switches_focus_only_in_replace_mode() {
    let mut find = FindDialogState::new(FindBarMode::Find, FindScope::Node);
    find.switch_focus();
    assert_eq!(find.focus(), find_bar::FindBarFocus::Query);

    let mut replace = FindDialogState::new(FindBarMode::Replace, FindScope::Node);
    replace.switch_focus();
    assert_eq!(replace.focus(), find_bar::FindBarFocus::Replacement);
    replace.switch_focus();
    assert_eq!(replace.focus(), find_bar::FindBarFocus::Query);
}

#[test]
fn status_projection_drives_no_matches_state() {
    let mut state = FindDialogState::new(FindBarMode::Find, FindScope::Node);
    state.set_status(FindBarStatus {
        current: None,
        total: 0,
    });
    assert!(state.is_no_matches());
    assert_eq!(state.status_text(), "0 / 0");

    state.set_status(FindBarStatus {
        current: Some(2),
        total: 5,
    });
    assert!(!state.is_no_matches());
    assert_eq!(state.status_text(), "3 / 5");
}

#[test]
fn open_in_retains_query_and_resets_snapshot() {
    let mut state = FindDialogState::new(FindBarMode::Find, FindScope::Node);
    state.set_query("retained");
    state.set_status(FindBarStatus {
        current: Some(0),
        total: 3,
    });
    state.open_in(FindBarMode::Replace, FindScope::AllNodes, "");
    assert_eq!(state.mode(), FindBarMode::Replace);
    assert_eq!(state.scope(), FindScope::AllNodes);
    assert_eq!(state.query(), "retained");
    assert!(!state.is_no_matches());
}

#[test]
fn find_view_constructs_without_window() {
    let state = FindDialogState::new(FindBarMode::Find, FindScope::Node);
    let _view = FindDialog::new(state, colors(), i18n());
}

// ---------------------------------------------------------------------------
// All matches list
// ---------------------------------------------------------------------------

fn sample_entries() -> Vec<MatchEntry> {
    let matches = [
        match_at(1, "alpha", 1),
        match_at(1, "beta", 4),
        match_at(2, "alpha gamma", 9),
    ];
    let names = std::collections::BTreeMap::new();
    matches
        .iter()
        .map(|m| MatchEntry::from_match(m, &names))
        .collect()
}

#[test]
fn all_matches_lists_all_entries_by_default() {
    let state = AllMatchesState::new(sample_entries());
    assert_eq!(state.entries().len(), 3);
    assert_eq!(state.filtered_indices().len(), 3);
    assert_eq!(state.selected_index(), Some(0));
}

#[test]
fn all_matches_filter_narrows_and_keeps_original_index() {
    let mut state = AllMatchesState::new(sample_entries());
    state.set_filter("alpha");
    assert_eq!(state.filtered_indices(), vec![0, 2]);
    assert_eq!(state.selected_index(), Some(0));

    state.move_down();
    assert_eq!(state.selected_index(), Some(2));
}

#[test]
fn all_matches_navigation_bounded() {
    let mut state = AllMatchesState::new(sample_entries());
    state.move_up();
    assert_eq!(state.selected(), 0);
    state.move_down();
    state.move_down();
    state.move_down();
    assert_eq!(state.selected(), 2);
}

#[test]
fn all_matches_confirm_jumps_to_selected_original_index() {
    let mut state = AllMatchesState::new(sample_entries());
    state.move_down();
    let outcome = state.confirm().expect("non-empty list confirms");
    match outcome {
        AllMatchesOutcome::Jump(index) => assert_eq!(*index, 1),
        AllMatchesOutcome::Close => panic!("expected jump"),
    }
}

#[test]
fn all_matches_empty_list_rejects_jump_and_cancels() {
    let mut state = AllMatchesState::new(Vec::new());
    assert!(state.is_empty());
    assert!(state.confirm().is_none());
    state.cancel();
    assert!(matches!(state.outcome(), Some(AllMatchesOutcome::Close)));
}

#[test]
fn all_matches_escape_cancels() {
    let mut state = AllMatchesState::new(sample_entries());
    let outcome = state.apply_key(&key("escape"));
    assert!(matches!(outcome, Some(AllMatchesOutcome::Close)));
}

#[test]
fn all_matches_enter_jumps() {
    let mut state = AllMatchesState::new(sample_entries());
    state.move_down();
    let outcome = state.apply_key(&key("enter"));
    match outcome {
        Some(AllMatchesOutcome::Jump(index)) => assert_eq!(*index, 1),
        other => panic!("expected jump, got {other:?}"),
    }
}

#[test]
fn all_matches_view_constructs_without_window() {
    let state = AllMatchesState::new(sample_entries());
    let _view = find_dialogs::AllMatchesDialog::new(state, colors(), i18n());
}

// ---------------------------------------------------------------------------
// No matches notice
// ---------------------------------------------------------------------------

#[test]
fn no_matches_state_names_query_and_confirms() {
    let mut state = NoMatchesState::new("alpha");
    assert!(state.inner().body().contains("alpha"));
    state.confirm();
    assert!(state.outcome().is_some());
}

#[test]
fn no_matches_empty_query_message() {
    let state = NoMatchesState::new("   ");
    assert!(state.inner().body().contains("empty"));
}

#[test]
fn no_matches_view_constructs_without_window() {
    let _view = NoMatchesDialog::new("alpha", colors(), i18n());
}

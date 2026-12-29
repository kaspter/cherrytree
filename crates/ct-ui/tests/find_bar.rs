//! T9.4 headless assertions for the inline find/replace bar and the tree
//! locate bar: state machine, Unicode input, full key map, option toggles,
//! empty-query guards, `FindAction` dispatch mapping over a mock host,
//! replace / replace-all status refresh, and the locate-bar submit/cancel
//! mapping.
//!
//! The GPUI view ([`find_bar::FindBarView`]) is constructed here without a
//! window; real interaction and the 1280x800 screenshots are collected by the
//! T9.5 Xvfb run.
//!
//! `lib.rs` does not export `find_bar` yet (write-domain: T9.5/A0 wires the
//! module declaration); the module is included by path below, and the local
//! shim modules re-export the public `ct-ui` items the state layer references.

#![forbid(unsafe_code)]

#[path = "../src/find_bar.rs"]
mod find_bar;

pub(crate) mod find_dialog {
    pub(crate) use ct_ui::find_dialog::FindAction;
}
pub(crate) mod navigation {
    pub(crate) use ct_ui::navigation::UiMessage;
}
pub(crate) mod i18n {
    pub(crate) use ct_ui::i18n::I18n;
}
pub(crate) mod theme {
    pub(crate) use ct_ui::theme::{Color, ShellColors};
}

use ct_ui::find_dialog::FindAction;
use find_bar::{
    FindBarEffect, FindBarFocus, FindBarHost, FindBarKey, FindBarMode, FindBarOptions,
    FindBarState, FindBarStatus, FindDirection, FindScope, TreeLocateBar, TreeLocateEffect,
    TreeLocateHost, apply_action, classify_key, replace_all, run_effect,
};
use navigation::UiMessage;

// ---------------------------------------------------------------------------
// Mock host
// ---------------------------------------------------------------------------

#[derive(Default)]
struct MockHost {
    finds: Vec<(String, FindBarOptions, FindDirection)>,
    nexts: usize,
    prevs: usize,
    replace_currents: Vec<String>,
    replace_alls: Vec<String>,
    closes: usize,
    tree_locates: Vec<String>,
    status: FindBarStatus,
    fail: Option<UiMessage>,
}

impl FindBarHost for MockHost {
    fn find(
        &mut self,
        query: &str,
        options: FindBarOptions,
        direction: FindDirection,
    ) -> Result<FindBarStatus, UiMessage> {
        self.finds.push((query.to_owned(), options, direction));
        self.fail.clone().map(Err).unwrap_or(Ok(self.status))
    }

    fn find_next(&mut self) -> Result<FindBarStatus, UiMessage> {
        self.nexts += 1;
        self.fail.clone().map(Err).unwrap_or(Ok(self.status))
    }

    fn find_previous(&mut self) -> Result<FindBarStatus, UiMessage> {
        self.prevs += 1;
        self.fail.clone().map(Err).unwrap_or(Ok(self.status))
    }

    fn replace_current(&mut self, replacement: &str) -> Result<FindBarStatus, UiMessage> {
        self.replace_currents.push(replacement.to_owned());
        self.fail.clone().map(Err).unwrap_or(Ok(self.status))
    }

    fn replace_all(&mut self, replacement: &str) -> Result<FindBarStatus, UiMessage> {
        self.replace_alls.push(replacement.to_owned());
        self.fail.clone().map(Err).unwrap_or(Ok(self.status))
    }

    fn status(&self) -> FindBarStatus {
        self.status
    }

    fn close(&mut self) {
        self.closes += 1;
    }

    fn open_tree_locate(&mut self, query: &str) -> Result<(), UiMessage> {
        self.tree_locates.push(query.to_owned());
        self.fail.clone().map(Err).unwrap_or(Ok(()))
    }
}

#[derive(Default)]
struct MockTreeHost {
    filters: Vec<String>,
    cleared: usize,
    located: usize,
}

impl TreeLocateHost for MockTreeHost {
    fn set_filter(&mut self, query: &str) {
        self.filters.push(query.to_owned());
    }
    fn clear_filter(&mut self) {
        self.cleared += 1;
    }
    fn locate_first(&mut self) {
        self.located += 1;
    }
}

fn status(current: Option<usize>, total: usize) -> FindBarStatus {
    FindBarStatus { current, total }
}

// ---------------------------------------------------------------------------
// Counter projection
// ---------------------------------------------------------------------------

#[test]
fn status_text_projects_current_total() {
    assert_eq!(status(Some(2), 5).status_text(), "3 / 5");
    assert_eq!(status(None, 5).status_text(), "0 / 5");
    assert_eq!(status(Some(0), 0).status_text(), "0 / 0");
    assert_eq!(FindBarStatus::default().status_text(), "0 / 0");
}

// ---------------------------------------------------------------------------
// Open / close state machine
// ---------------------------------------------------------------------------

#[test]
fn open_sets_mode_scope_focus_and_clears_previous_status() {
    let mut state = FindBarState::new();
    state.open_in(FindBarMode::Replace, FindScope::AllNodes, "alpha");

    assert!(state.open);
    assert_eq!(state.mode, FindBarMode::Replace);
    assert_eq!(state.scope, FindScope::AllNodes);
    assert_eq!(state.focus, FindBarFocus::Query);
    assert_eq!(state.query, "alpha");
    assert_eq!(state.status, FindBarStatus::default());
    assert!(state.error.is_none());
}

#[test]
fn close_retains_buffers_and_options_but_clears_status_and_error() {
    let mut state = FindBarState::new();
    state.open_in(FindBarMode::Find, FindScope::Node, "alpha");
    state.set_replacement("beta");
    state.toggle_case();
    state.status = status(Some(1), 4);
    state.set_error(UiMessage::warning("boom".to_owned()));

    state.close();
    assert!(!state.open);
    assert_eq!(state.query, "alpha");
    assert_eq!(state.replacement, "beta");
    assert!(state.options.case_sensitive);
    assert_eq!(state.status, FindBarStatus::default());
    assert!(state.error.is_none());

    // Reopen keeps the retained query/buffer/options.
    state.open_in(FindBarMode::Find, FindScope::Node, "");
    assert_eq!(state.query, "alpha");
    assert_eq!(state.replacement, "beta");
    assert!(state.options.case_sensitive);
}

// ---------------------------------------------------------------------------
// Text input: Unicode and Backspace
// ---------------------------------------------------------------------------

#[test]
fn unicode_input_and_backspace() {
    let mut state = FindBarState::new();
    state.open_in(FindBarMode::Find, FindScope::Node, "");

    for ch in ['中', '文', '测', '试'] {
        let effect = state.apply_key(FindBarKey::Character(ch));
        assert_eq!(effect, FindBarEffect::Insert(ch));
    }
    assert_eq!(state.query, "中文测试");

    let effect = state.apply_key(FindBarKey::Backspace);
    assert_eq!(effect, FindBarEffect::Backspace);
    assert_eq!(state.query, "中文测");

    let effect = state.apply_key(FindBarKey::Delete);
    assert_eq!(effect, FindBarEffect::Backspace);
    assert_eq!(state.query, "中文");
}

#[test]
fn replacement_entry_receives_text_in_replace_mode() {
    let mut state = FindBarState::new();
    state.open_in(FindBarMode::Replace, FindScope::Node, "alpha");
    state.switch_focus();
    assert_eq!(state.focus, FindBarFocus::Replacement);

    state.apply_key(FindBarKey::Character('β'));
    assert_eq!(state.replacement, "β");
    assert!(state.query == "alpha");
}

// ---------------------------------------------------------------------------
// Key map
// ---------------------------------------------------------------------------

#[test]
fn enter_in_find_mode_finds_forward() {
    let mut state = FindBarState::new();
    state.open_in(FindBarMode::Find, FindScope::Node, "alpha");
    let effect = state.apply_key(FindBarKey::Enter);
    assert_eq!(effect, FindBarEffect::FindForward);
}

#[test]
fn enter_in_replace_mode_replaces_current_and_advances() {
    let mut state = FindBarState::new();
    state.open_in(FindBarMode::Replace, FindScope::Node, "alpha");
    state.set_replacement("beta");
    let effect = state.apply_key(FindBarKey::Enter);
    assert_eq!(effect, FindBarEffect::ReplaceCurrent);
}

#[test]
fn shift_enter_and_f4_find_backward_f3_next_f6_replace() {
    let mut state = FindBarState::new();
    state.open_in(FindBarMode::Find, FindScope::Node, "alpha");

    assert_eq!(
        state.apply_key(FindBarKey::ShiftEnter),
        FindBarEffect::FindBackward
    );
    assert_eq!(state.apply_key(FindBarKey::F4), FindBarEffect::FindBackward);
    assert_eq!(state.apply_key(FindBarKey::F3), FindBarEffect::FindForward);

    state.mode = FindBarMode::Replace;
    assert_eq!(
        state.apply_key(FindBarKey::F6),
        FindBarEffect::ReplaceCurrent
    );
}

#[test]
fn tab_switches_focus_only_in_replace_mode() {
    let mut state = FindBarState::new();
    state.open_in(FindBarMode::Find, FindScope::Node, "alpha");
    let effect = state.apply_key(FindBarKey::Tab);
    assert_eq!(effect, FindBarEffect::SwitchFocus);
    assert_eq!(state.focus, FindBarFocus::Query);

    state.mode = FindBarMode::Replace;
    let effect = state.apply_key(FindBarKey::Tab);
    assert_eq!(effect, FindBarEffect::SwitchFocus);
    assert_eq!(state.focus, FindBarFocus::Replacement);
}

#[test]
fn escape_closes_bar() {
    let mut state = FindBarState::new();
    state.open_in(FindBarMode::Find, FindScope::Node, "alpha");
    let effect = state.apply_key(FindBarKey::Escape);
    assert_eq!(effect, FindBarEffect::Close);
    assert!(!state.open);
}

#[test]
fn closed_bar_ignores_keys() {
    let mut state = FindBarState::new();
    assert_eq!(
        state.apply_key(FindBarKey::Character('a')),
        FindBarEffect::None
    );
    assert_eq!(state.apply_key(FindBarKey::Enter), FindBarEffect::None);
    assert_eq!(state.apply_key(FindBarKey::Escape), FindBarEffect::None);
}

// ---------------------------------------------------------------------------
// classify_key
// ---------------------------------------------------------------------------

#[test]
fn classify_key_maps_bar_keys() {
    let ch = Some("中".to_owned());
    assert_eq!(
        classify_key("enter", &None, false, false, false, false, false),
        FindBarKey::Enter
    );
    assert_eq!(
        classify_key("kp_enter", &None, true, false, false, false, false),
        FindBarKey::ShiftEnter
    );
    assert_eq!(
        classify_key("f3", &None, false, false, false, false, false),
        FindBarKey::F3
    );
    assert_eq!(
        classify_key("f4", &None, false, false, false, false, false),
        FindBarKey::F4
    );
    assert_eq!(
        classify_key("f6", &None, false, false, false, false, false),
        FindBarKey::F6
    );
    assert_eq!(
        classify_key("tab", &None, false, false, false, false, false),
        FindBarKey::Tab
    );
    assert_eq!(
        classify_key("escape", &None, false, false, false, false, false),
        FindBarKey::Escape
    );
    assert_eq!(
        classify_key("backspace", &None, false, false, false, false, false),
        FindBarKey::Backspace
    );
    assert_eq!(
        classify_key("delete", &None, false, false, false, false, false),
        FindBarKey::Delete
    );
    assert_eq!(
        classify_key("a", &ch, false, false, false, false, false),
        FindBarKey::Character('中')
    );
    // Ctrl/Alt/Super/Function chords are left to the shell.
    assert_eq!(
        classify_key("f", &ch, false, true, false, false, false),
        FindBarKey::Ignored
    );
    assert_eq!(
        classify_key("f", &ch, false, false, true, false, false),
        FindBarKey::Ignored
    );
}

// ---------------------------------------------------------------------------
// Empty-query guard
// ---------------------------------------------------------------------------

#[test]
fn empty_query_blocks_find_and_replace_without_host_call() {
    let mut state = FindBarState::new();
    state.open_in(FindBarMode::Find, FindScope::Node, "");
    let mut host = MockHost::default();

    let result = run_effect(&mut state, FindBarEffect::FindForward, &mut host);
    assert!(result.is_err());
    assert!(state.error.is_some());
    assert_eq!(host.nexts, 0);
    assert_eq!(host.finds.len(), 0);

    state.open_in(FindBarMode::Replace, FindScope::Node, "");
    let result = run_effect(&mut state, FindBarEffect::ReplaceCurrent, &mut host);
    assert!(result.is_err());
    assert_eq!(host.replace_currents.len(), 0);
}

// ---------------------------------------------------------------------------
// apply_action mapping
// ---------------------------------------------------------------------------

#[test]
fn open_in_node_runs_fresh_search_forward() {
    let mut state = FindBarState::new();
    let mut host = MockHost {
        status: status(Some(0), 3),
        ..Default::default()
    };

    state.set_query("alpha");
    let result = apply_action(&mut state, FindAction::OpenInNode, &mut host);

    assert!(result.is_ok());
    assert_eq!(state.scope, FindScope::Node);
    assert_eq!(state.mode, FindBarMode::Find);
    assert_eq!(host.finds.len(), 1);
    let (query, options, direction) = &host.finds[0];
    assert_eq!(query, "alpha");
    assert_eq!(*direction, FindDirection::Forward);
    assert!(!options.case_sensitive);
    assert_eq!(state.status, status(Some(0), 3));
}

#[test]
fn open_in_all_nodes_runs_fresh_search() {
    let mut state = FindBarState::new();
    let mut host = MockHost::default();
    state.set_query("alpha");

    apply_action(&mut state, FindAction::OpenInAllNodes, &mut host).expect("open all");
    assert_eq!(state.scope, FindScope::AllNodes);
    assert_eq!(host.finds.len(), 1);
}

#[test]
fn open_in_node_names_routes_to_tree_locate() {
    let mut state = FindBarState::new();
    let mut host = MockHost::default();
    state.set_query("node");

    let result = apply_action(&mut state, FindAction::OpenInNodeNames, &mut host);
    assert!(result.is_ok());
    assert_eq!(state.scope, FindScope::NodeNames);
    assert_eq!(host.tree_locates, vec!["node".to_owned()]);
    assert_eq!(host.finds.len(), 0);
}

#[test]
fn next_previous_iterate_current_snapshot() {
    let mut state = FindBarState::new();
    let mut host = MockHost::default();
    state.open_in(FindBarMode::Find, FindScope::Node, "alpha");

    apply_action(&mut state, FindAction::Next, &mut host).expect("next");
    apply_action(&mut state, FindAction::Previous, &mut host).expect("previous");
    assert_eq!(host.nexts, 1);
    assert_eq!(host.prevs, 1);
}

#[test]
fn replace_in_node_and_all_open_replace_panel() {
    let mut state = FindBarState::new();
    let mut host = MockHost::default();
    state.set_query("alpha");

    apply_action(&mut state, FindAction::ReplaceInNode, &mut host).expect("replace node");
    assert_eq!(state.mode, FindBarMode::Replace);
    assert_eq!(state.scope, FindScope::Node);

    apply_action(&mut state, FindAction::ReplaceInAllNodes, &mut host).expect("replace all");
    assert_eq!(state.scope, FindScope::AllNodes);
    assert_eq!(host.finds.len(), 2);
}

#[test]
fn replace_again_calls_host_replace_current_with_replacement() {
    let mut state = FindBarState::new();
    let mut host = MockHost::default();
    state.open_in(FindBarMode::Replace, FindScope::Node, "alpha");
    state.set_replacement("beta");

    apply_action(&mut state, FindAction::ReplaceAgain, &mut host).expect("replace again");
    assert_eq!(host.replace_currents, vec!["beta".to_owned()]);
}

#[test]
fn show_all_matches_is_reserved_and_not_faked() {
    let mut state = FindBarState::new();
    let mut host = MockHost::default();

    let result = apply_action(&mut state, FindAction::ShowAllMatches, &mut host);
    assert!(result.is_err());
    assert!(state.error.is_some());
    // No host search/replace outlet is touched by the reserved panel.
    assert_eq!(host.finds.len(), 0);
    assert_eq!(host.nexts, 0);
    assert_eq!(host.replace_currents.len(), 0);
}

#[test]
fn replace_all_calls_host_and_refreshes_status() {
    let mut state = FindBarState::new();
    let mut host = MockHost {
        status: status(None, 0),
        ..Default::default()
    };
    state.open_in(FindBarMode::Replace, FindScope::Node, "alpha");
    state.set_replacement("beta");

    let result = replace_all(&mut state, &mut host);
    assert!(result.is_ok());
    assert_eq!(host.replace_alls, vec!["beta".to_owned()]);
    assert_eq!(state.status, status(None, 0));
}

#[test]
fn host_error_is_recorded_and_counter_untouched() {
    let mut state = FindBarState::new();
    let mut host = MockHost {
        fail: Some(UiMessage::warning("session expired".to_owned())),
        ..Default::default()
    };
    state.open_in(FindBarMode::Find, FindScope::Node, "alpha");
    state.status = status(Some(3), 9);

    let result = apply_action(&mut state, FindAction::Next, &mut host);
    assert!(result.is_err());
    assert_eq!(state.error.as_ref().unwrap().text, "session expired");
    // Previous counter stays untouched on failure.
    assert_eq!(state.status, status(Some(3), 9));
}

// ---------------------------------------------------------------------------
// Option toggles reach the fresh search
// ---------------------------------------------------------------------------

#[test]
fn toggled_options_are_passed_to_host_find() {
    let mut state = FindBarState::new();
    let mut host = MockHost::default();
    state.set_query("alpha");
    state.toggle_case();
    state.toggle_regex();

    apply_action(&mut state, FindAction::OpenInNode, &mut host).expect("open");
    let (_, options, _) = &host.finds[0];
    assert!(options.case_sensitive);
    assert!(options.regex);
}

// ---------------------------------------------------------------------------
// Close effect notifies host
// ---------------------------------------------------------------------------

#[test]
fn close_effect_notifies_host() {
    let mut state = FindBarState::new();
    let mut host = MockHost::default();
    state.open_in(FindBarMode::Find, FindScope::Node, "alpha");

    let effect = state.apply_key(FindBarKey::Escape);
    run_effect(&mut state, effect, &mut host).expect("close");
    assert_eq!(host.closes, 1);
    assert!(!state.open);
}

// ---------------------------------------------------------------------------
// Tree locate bar
// ---------------------------------------------------------------------------

#[test]
fn locate_bar_submit_filters_and_locates_first() {
    let mut bar = TreeLocateBar::new();
    let mut tree = MockTreeHost::default();

    bar.open("");
    for ch in ['笔', '记'] {
        assert_eq!(
            bar.apply_key(FindBarKey::Character(ch)),
            TreeLocateEffect::Insert(ch)
        );
    }
    assert_eq!(bar.query, "笔记");

    bar.apply_key(FindBarKey::Enter);
    bar.submit(&mut tree);
    assert_eq!(tree.filters, vec!["笔记".to_owned()]);
    assert_eq!(tree.located, 1);
}

#[test]
fn locate_bar_cancel_clears_filter_and_closes() {
    let mut bar = TreeLocateBar::new();
    let mut tree = MockTreeHost::default();

    bar.open("笔记");
    let effect = bar.apply_key(FindBarKey::Escape);
    assert_eq!(effect, TreeLocateEffect::Cancel);
    bar.cancel(&mut tree);

    assert!(tree.filters.is_empty());
    assert_eq!(tree.cleared, 1);
    assert!(!bar.open);
}

#[test]
fn locate_bar_backspace_and_closed_ignored() {
    let mut bar = TreeLocateBar::new();
    bar.open("笔记");
    bar.apply_key(FindBarKey::Backspace);
    assert_eq!(bar.query, "笔");

    let mut empty = TreeLocateBar::new();
    assert_eq!(
        empty.apply_key(FindBarKey::Character('x')),
        TreeLocateEffect::None
    );
    assert_eq!(empty.apply_key(FindBarKey::Enter), TreeLocateEffect::None);
}

// ---------------------------------------------------------------------------
// View signature assertion (compile-time, no window)
// ---------------------------------------------------------------------------

#[test]
fn view_public_signatures_match_shell_forward_expectations() {
    use gpui_kit::{Context, KeyDownEvent, Window};

    let _: fn(
        &mut find_bar::FindBarView,
        &KeyDownEvent,
        &mut Window,
        &mut Context<find_bar::FindBarView>,
    ) = find_bar::FindBarView::handle_key;
}

//! T11.3 headless assertions for the preferences dialog.
//!
//! Drives the display-free [`PrefsDialogState`] / [`PrefTransferState`]
//! machines: 12-page order, tab navigation, valid / invalid edits, dirty
//! tracking, Apply / Cancel outcomes, restart-reason prompts, dependency
//! gating, the special-character set selector and the import / export
//! confirmation flow. The GPUI projections are constructed headlessly; real
//! window mounting, focus ownership and 1280×800 screenshots are collected by
//! the T11.7 Xvfb run.

#![forbid(unsafe_code)]

use ct_ui::dialogs::message::MessageButton;
use ct_ui::i18n::{I18n, StdEnv};
use ct_ui::prefs::{PrefError, PrefModel, PrefValue, RestartFlags};
use ct_ui::theme::Color;
use ct_ui::theme::ShellColors;
// Module aliases so `crate::dialogs::*` / `crate::prefs::*` / `crate::theme::*`
// / `crate::i18n::*` resolve inside the path-included `prefs.rs` module.
use ct_ui::{dialogs, i18n, prefs, theme};

use ct_storage::config::ConfigFile;

#[path = "../src/dialogs/prefs.rs"]
#[allow(dead_code)]
mod prefs_dialog;

use prefs_dialog::{
    PrefTransferDirection, PrefTransferOutcome, PrefTransferState, PrefTransferView, PrefsDialog,
    PrefsDialogState, PrefsOutcome,
};

fn fresh_state() -> PrefsDialogState {
    PrefsDialogState::new(PrefModel::new(ConfigFile::default()))
}

// ---------------------------------------------------------------------------
// Page structure
// ---------------------------------------------------------------------------

#[test]
fn tabs_match_upstream_order_and_each_page_is_populated() {
    let state = fresh_state();
    assert_eq!(state.tab_count(), 12);

    let expected = [
        "text_n_code",
        "rich_text",
        "format",
        "plain_text_n_code",
        "special_characters",
        "tree",
        "theme",
        "interface",
        "links",
        "toolbar",
        "keyboard_shortcuts",
        "miscellaneous",
    ];
    let ids: Vec<&str> = PrefsDialogState::tabs()
        .iter()
        .map(|page| page.id)
        .collect();
    assert_eq!(ids, expected);

    for page in PrefsDialogState::tabs() {
        assert!(!page.groups.is_empty(), "page {} has no group", page.id);
        for group in page.groups {
            assert!(!group.items.is_empty(), "group {} is empty", group.label);
        }
    }
}

#[test]
fn select_tab_by_index_and_id() {
    let mut state = fresh_state();

    state.select_tab(5).expect("index 5 exists");
    assert_eq!(state.current_tab().id, "tree");

    state
        .select_tab_by_id("miscellaneous")
        .expect("id resolves");
    assert_eq!(state.current_tab_index(), 11);
    assert_eq!(state.current_tab().id, "miscellaneous");

    assert!(state.select_tab(12).is_err());
    assert!(state.select_tab_by_id("no_such_page").is_err());
}

// ---------------------------------------------------------------------------
// Editing, validation and dirty tracking
// ---------------------------------------------------------------------------

#[test]
fn valid_edit_roundtrips_and_marks_dirty() {
    let mut state = fresh_state();

    state
        .edit("editor.auto_indent", PrefValue::Bool(false))
        .expect("bool accepted");
    assert_eq!(
        state.get("editor.auto_indent").expect("read back"),
        PrefValue::Bool(false)
    );

    state
        .edit("editor.tabs_width", PrefValue::Int(8))
        .expect("int accepted");
    assert_eq!(
        state.get("editor.tabs_width").expect("read back"),
        PrefValue::Int(8)
    );

    assert!(state.dirty());
    let dirty = state.dirty_items();
    assert!(dirty.contains(&"editor.auto_indent"));
    assert!(dirty.contains(&"editor.tabs_width"));
}

#[test]
fn invalid_edit_is_rejected_and_keeps_previous_value() {
    let mut state = fresh_state();

    let rejected = state
        .edit("editor.tabs_width", PrefValue::Int(99))
        .expect_err("out of range rejected");
    assert!(matches!(rejected, PrefError::OutOfRange { .. }));
    assert!(state.field_error("editor.tabs_width").is_some());
    assert_eq!(
        state.get("editor.tabs_width").expect("default retained"),
        PrefValue::Int(4)
    );

    let rejected = state
        .edit("editor.cursor_blink", PrefValue::String("9".to_string()))
        .expect_err("enum member rejected");
    assert!(matches!(rejected, PrefError::InvalidValue(..)));

    let rejected = state
        .edit("editor.auto_indent", PrefValue::Int(1))
        .expect_err("kind mismatch rejected");
    assert!(matches!(rejected, PrefError::KindMismatch(..)));

    assert!(!state.dirty(), "rejected writes must not mark dirty");
}

#[test]
fn edit_raw_parses_and_validates_text() {
    let mut state = fresh_state();

    state
        .edit_raw("editor.tabs_width", "10")
        .expect("int text accepted");
    assert_eq!(
        state.get("editor.tabs_width").expect("read back"),
        PrefValue::Int(10)
    );

    assert!(state.edit_raw("editor.tabs_width", "99").is_err());
    assert!(state.edit_raw("editor.auto_indent", "maybe").is_err());

    state
        .edit_raw("editor.auto_indent", "false")
        .expect("bool text accepted");
    assert_eq!(
        state.get("editor.auto_indent").expect("read back"),
        PrefValue::Bool(false)
    );
}

#[test]
fn dependency_gating_hides_gated_item() {
    let state = fresh_state();
    assert!(!state.is_visible("editor.spell_check_lang"));
    let hidden = state
        .get("editor.spell_check_lang")
        .expect_err("gated item hidden");
    assert!(matches!(hidden, PrefError::HiddenByDependency(_)));
}

// ---------------------------------------------------------------------------
// Apply / Cancel outcomes
// ---------------------------------------------------------------------------

#[test]
fn apply_commits_working_copy_delta() {
    let mut state = fresh_state();
    state
        .edit("editor.tabs_width", PrefValue::Int(10))
        .expect("write accepted");

    let outcome = state.apply().expect("commit succeeds");
    match outcome {
        PrefsOutcome::Applied {
            config,
            restart_flags,
        } => {
            assert_eq!(config.raw().get_raw("editor", "tabs_width"), Some("10"));
            assert_eq!(restart_flags, RestartFlags::NONE);
        }
        PrefsOutcome::Cancelled => panic!("expected Applied outcome"),
    }
    assert!(state.outcome().is_some());
}

#[test]
fn cancel_discards_working_copy() {
    let mut state = fresh_state();
    state
        .edit("editor.tabs_width", PrefValue::Int(10))
        .expect("write accepted");

    let outcome = state.cancel();
    assert!(matches!(outcome, PrefsOutcome::Cancelled));
    assert!(state.outcome().is_some());
}

// ---------------------------------------------------------------------------
// Restart reasons
// ---------------------------------------------------------------------------

#[test]
fn restart_flags_accumulate_and_build_prompt() {
    let mut state = fresh_state();

    state
        .edit("editor.auto_indent", PrefValue::Bool(false))
        .expect("immediate-effect item");
    assert!(!state.needs_restart());
    assert!(state.build_restart_prompt().is_none());

    state
        .edit(
            "colors.monospace_fg",
            PrefValue::Color(Color::parse("#ff8800").expect("hex color")),
        )
        .expect("restart-class item");
    assert!(state.needs_restart());
    assert!(state.restart_flags().bits() & RestartFlags::COLOR.bits() != 0);

    let prompt = state.build_restart_prompt().expect("prompt built");
    assert!(prompt.body().to_lowercase().contains("restart"));
    assert!(state.restart_reasons().contains(&"Colors"));
    assert!(state.restart_message().contains("Colors"));
}

// ---------------------------------------------------------------------------
// Special character set selector
// ---------------------------------------------------------------------------

#[test]
fn special_charset_select_add_and_remove() {
    let mut state = fresh_state();
    state
        .select_tab_by_id("special_characters")
        .expect("special chars page");

    let items = state.charset_items();
    assert!(!items.is_empty());

    state.select_charset(0);
    let selected = state.charset_selected().expect("selected charset");
    assert!(selected.id.starts_with("editor."));

    let before = state.charset_chars();
    assert!(!before.is_empty());

    state.charset_add('X').expect("char added");
    let after_add = state.charset_chars();
    assert!(after_add.contains(&'X'));
    assert_eq!(after_add.len(), before.len() + 1);

    // Duplicate add keeps the set stable.
    state.charset_add('X').expect("duplicate ignored");
    assert_eq!(state.charset_chars().len(), after_add.len());

    let index = after_add.iter().position(|c| *c == 'X').expect("X present");
    state.charset_remove(index).expect("char removed");
    assert_eq!(state.charset_chars(), before);

    assert!(state.charset_remove(999).is_err());
}

// ---------------------------------------------------------------------------
// Import / export confirmation flow
// ---------------------------------------------------------------------------

#[test]
fn transfer_import_flow_confirm_then_yes() {
    let mut import = PrefTransferState::import("/tmp/prefs.ini");
    assert_eq!(import.direction(), PrefTransferDirection::Import);
    import.set_path("/tmp/prefs.ini");
    assert!(import.entry().error().is_none());

    // First confirmation moves to the overwrite question.
    assert!(import.confirm_path().is_none());
    assert_eq!(import.phase_label(), "confirm");

    // No returns to the path entry phase.
    import.decide_overwrite(MessageButton::No);
    assert_eq!(import.phase_label(), "path");

    // Re-confirm and accept overwrite.
    import.confirm_path();
    let outcome = import
        .decide_overwrite(MessageButton::Yes)
        .expect("outcome recorded");
    match outcome {
        PrefTransferOutcome::Import { path } => assert_eq!(path, "/tmp/prefs.ini"),
        other => panic!("expected Import outcome, got {other:?}"),
    }
}

#[test]
fn transfer_export_flow_and_empty_path_rejected() {
    let mut export = PrefTransferState::export("/tmp/out.ini");
    export.confirm_path();
    let outcome = export
        .decide_overwrite(MessageButton::Yes)
        .expect("outcome recorded");
    assert!(matches!(outcome, PrefTransferOutcome::Export { .. }));

    // Empty path fails validation and keeps the dialog open.
    let mut empty = PrefTransferState::export("");
    assert!(empty.confirm_path().is_none());
    assert!(empty.entry().error().is_some());
    assert!(empty.is_open());
}

#[test]
fn transfer_cancel_discards_path() {
    let mut cancelled = PrefTransferState::import("/tmp/x.ini");
    cancelled.cancel();
    assert!(matches!(
        cancelled.outcome(),
        Some(PrefTransferOutcome::Cancelled)
    ));
}

// ---------------------------------------------------------------------------
// View construction (headless)
// ---------------------------------------------------------------------------

#[test]
fn views_constructible_headless() {
    let i18n = I18n::new(Some("en"), &StdEnv).expect("en catalog builds");

    let state = fresh_state();
    let view = PrefsDialog::new(state, ShellColors::default(), i18n.clone());
    assert!(view.state().is_open());

    let transfer = PrefTransferView::new(
        PrefTransferState::export("/tmp/x.ini"),
        ShellColors::default(),
        i18n,
    );
    assert!(transfer.state().is_open());
}

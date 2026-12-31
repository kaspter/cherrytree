//! T11.2 headless assertions for the M11 dialog foundation.
//!
//! Exercises the display-free state machines and the frame keyboard routing
//! without a GPUI window: Esc / Enter / Tab semantics, validation-failure
//! keep-open, empty chooser list, invalid color hex / date, question
//! yes/no and the Info / Warning / Error default buttons. The real GPUI
//! views are compiled behind their `Render` implementations; interaction and
//! 1280×800 screenshots are collected by the T11.7 Xvfb run.

#![forbid(unsafe_code)]

use std::sync::Arc;

use ct_ui::dialogs::frame::{
    DialogButton, DialogButtonRole, DialogFrameSpec, DialogKey, DialogOutcome, FocusCycle,
    FrameAction, classify_frame_key,
};
use ct_ui::dialogs::input::{
    ChooseItemEntry, ChooseItemState, ColorPickState, DateQuick, DateSelectState, DateValue,
    EntryOutcome, TextEntryState, TextValidator,
};
use ct_ui::dialogs::message::{MessageButton, MessageState};
use ct_ui::theme::Color;

fn key(name: &str) -> DialogKey {
    DialogKey::new(name, None)
}

// ---------------------------------------------------------------------------
// Frame routing
// ---------------------------------------------------------------------------

#[test]
fn frame_escape_cancels() {
    assert_eq!(classify_frame_key(&key("escape")), FrameAction::Cancel);
}

#[test]
fn frame_enter_confirms() {
    assert_eq!(classify_frame_key(&key("enter")), FrameAction::Confirm);
}

#[test]
fn frame_tab_cycles_focus() {
    assert_eq!(classify_frame_key(&key("tab")), FrameAction::FocusNext);
    assert_eq!(
        classify_frame_key(&key("iso_left_tab")),
        FrameAction::FocusPrev
    );
}

#[test]
fn frame_chord_keys_fall_through() {
    let chord = DialogKey::new("enter", None).with_modifiers(false, true, false, false);
    assert_eq!(classify_frame_key(&chord), FrameAction::None);
    let alt_chord = DialogKey::new("escape", None).with_modifiers(false, false, true, false);
    assert_eq!(classify_frame_key(&alt_chord), FrameAction::None);
}

#[test]
fn frame_focus_cycle_wraps_and_empty_is_safe() {
    let mut cycle = FocusCycle::new(3);
    assert_eq!(cycle.index(), 0);
    cycle.next();
    cycle.next();
    cycle.next();
    assert_eq!(cycle.index(), 0);
    cycle.prev();
    assert_eq!(cycle.index(), 2);

    let mut empty = FocusCycle::new(0);
    empty.next();
    empty.prev();
    assert_eq!(empty.index(), 0);
}

#[test]
fn frame_spec_default_index_and_outcome_mapping() {
    let mut spec = DialogFrameSpec::new("Title");
    spec.buttons = vec![
        DialogButton::new("OK", DialogButtonRole::Positive).with_default(true),
        DialogButton::new("Cancel", DialogButtonRole::Negative),
        DialogButton::new("Help", DialogButtonRole::Other),
    ];
    spec.default_button = Some(7); // out of range: rejected
    assert_eq!(spec.default_button_index(), None);
    spec.default_button = Some(0);
    assert_eq!(spec.default_button_index(), Some(0));

    assert_eq!(
        DialogFrameSpec::outcome_for(&spec.buttons[0]),
        DialogOutcome::Confirmed
    );
    assert_eq!(
        DialogFrameSpec::outcome_for(&spec.buttons[1]),
        DialogOutcome::Cancelled
    );
    assert_eq!(
        DialogFrameSpec::outcome_for(&spec.buttons[2]),
        DialogOutcome::Custom("Help".to_owned())
    );
}

// ---------------------------------------------------------------------------
// Message dialog
// ---------------------------------------------------------------------------

#[test]
fn question_yes_and_no_outcomes() {
    let mut state = MessageState::question("Delete?", "Really delete this node?");
    let yes = state.decide(MessageButton::Yes).expect("yes accepted");
    assert!(yes.confirmed);
    assert!(state.is_confirmed());
    assert!(!state.is_cancelled());

    let mut no = MessageState::question("Delete?", "Really delete this node?");
    let no_outcome = no.decide(MessageButton::No).expect("no accepted");
    assert!(!no_outcome.confirmed);
    assert!(no.is_cancelled());
}

#[test]
fn question_enter_confirms_default_yes() {
    let mut state = MessageState::question("Overwrite?", "File exists.");
    let outcome = state
        .apply_key(&key("enter"))
        .expect("enter decides default");
    assert_eq!(outcome.button, MessageButton::Yes);
    assert!(outcome.confirmed);
}

#[test]
fn info_warning_error_default_ok() {
    let mut info = MessageState::info("Saved", "Document saved.");
    let outcome = info.apply_key(&key("enter")).expect("info enter");
    assert_eq!(outcome.button, MessageButton::Ok);
    assert!(outcome.confirmed);

    let mut warning = MessageState::warning("Memory", "Getting low on memory.");
    let outcome = warning.apply_key(&key("enter")).expect("warning enter");
    assert_eq!(outcome.button, MessageButton::Ok);

    let mut error = MessageState::error("Failed", "Could not open file.");
    let outcome = error.apply_key(&key("enter")).expect("error enter");
    assert_eq!(outcome.button, MessageButton::Ok);
}

#[test]
fn escape_without_cancel_button_leaves_state_open() {
    let mut info = MessageState::info("Saved", "Document saved.");
    assert!(info.apply_key(&key("escape")).is_none());
    assert!(info.outcome().is_none());
}

#[test]
fn escape_on_cancel_button_dialog_cancels() {
    let mut state = MessageState::new(
        ct_ui::dialogs::message::MessageKind::Question,
        "Discard?",
        "Unsaved changes will be lost.",
        vec![MessageButton::Yes, MessageButton::No, MessageButton::Cancel],
        MessageButton::No,
    );
    let outcome = state.apply_key(&key("escape")).expect("escape cancels");
    assert_eq!(outcome.button, MessageButton::Cancel);
    assert!(!outcome.confirmed);
}

#[test]
fn unknown_button_is_rejected() {
    let mut state = MessageState::info("Saved", "Document saved.");
    assert!(state.decide(MessageButton::Yes).is_none());
    assert!(state.outcome().is_none());
}

// ---------------------------------------------------------------------------
// Text entry
// ---------------------------------------------------------------------------

#[test]
fn text_entry_valid_confirms_value() {
    let validator: TextValidator = Arc::new(|s: &str| {
        if s.starts_with("node:") {
            Ok(())
        } else {
            Err("Must start with node:".to_owned())
        }
    });
    let mut state = TextEntryState::new("", false, Some(validator));
    state.set_value("node:chapter-1");
    let outcome = state.confirm().expect("valid entry confirms");
    assert_eq!(
        outcome,
        EntryOutcome::Confirmed("node:chapter-1".to_owned())
    );
}

#[test]
fn text_entry_invalid_keeps_open_until_fixed() {
    let validator: TextValidator = Arc::new(|s: &str| {
        if s.starts_with("node:") {
            Ok(())
        } else {
            Err("Must start with node:".to_owned())
        }
    });
    let mut state = TextEntryState::new("", false, Some(validator));
    state.set_value("plain");
    assert!(state.confirm().is_none());
    assert!(state.error().is_some());
    assert!(state.outcome().is_none());
    assert!(state.is_open());

    state.set_value("node:fixed");
    assert!(state.confirm().is_some());
    assert!(state.error().is_none());
}

#[test]
fn text_entry_escape_cancels() {
    let mut state = TextEntryState::new("draft", false, None);
    let outcome = state.apply_key(&key("escape")).expect("escape cancels");
    assert_eq!(outcome, EntryOutcome::Cancelled);
}

#[test]
fn multiline_enter_inserts_newline_instead_of_confirm() {
    let mut state = TextEntryState::new("", true, None);
    let outcome = state.apply_key(&key("enter"));
    assert!(outcome.is_none());
    assert_eq!(state.value(), "\n");
    assert!(state.is_open());
}

#[test]
fn text_entry_char_and_backspace() {
    let mut state = TextEntryState::new("", false, None);
    let typed = DialogKey::new("a", Some('a'));
    state.apply_key(&typed);
    state.apply_key(&typed);
    assert_eq!(state.value(), "aa");
    state.apply_key(&key("backspace"));
    assert_eq!(state.value(), "a");
}

// ---------------------------------------------------------------------------
// Item chooser
// ---------------------------------------------------------------------------

fn sample_items() -> Vec<ChooseItemEntry> {
    vec![
        ChooseItemEntry::new("Chapter One", "node-1"),
        ChooseItemEntry::new("Chapter Two", "node-2"),
        ChooseItemEntry::new("Appendix", "node-3"),
    ]
}

#[test]
fn choose_empty_list_never_panics_and_confirms_none() {
    let mut state = ChooseItemState::new(Vec::new());
    state.move_up();
    state.move_down();
    assert!(state.selected().is_none());
    assert!(state.confirm().is_none());
    assert!(state.is_open());
}

#[test]
fn choose_filter_is_case_insensitive_substring() {
    let mut state = ChooseItemState::new(sample_items());
    state.set_filter("two");
    assert_eq!(state.filtered().len(), 1);
    assert_eq!(state.selected().expect("one match").value, "node-2");

    state.set_filter("chapter");
    assert_eq!(state.filtered().len(), 2);
}

#[test]
fn choose_selection_stays_bounded() {
    let mut state = ChooseItemState::new(sample_items());
    state.move_down();
    state.move_down();
    state.move_down(); // already at last
    assert_eq!(state.selected().expect("selected").value, "node-3");
    state.move_up();
    state.move_up();
    state.move_up(); // already at first
    assert_eq!(state.selected().expect("selected").value, "node-1");
}

#[test]
fn choose_confirm_returns_value_and_escape_cancels() {
    let mut state = ChooseItemState::new(sample_items());
    let outcome = state.confirm().expect("first entry confirms");
    assert_eq!(outcome, EntryOutcome::Confirmed("node-1".to_owned()));

    let mut cancelled = ChooseItemState::new(sample_items());
    let outcome = cancelled.apply_key(&key("escape")).expect("escape cancels");
    assert_eq!(outcome, EntryOutcome::Cancelled);
}

#[test]
fn choose_filter_typing_and_backspace() {
    let mut state = ChooseItemState::new(sample_items());
    state.apply_key(&DialogKey::new("c", Some('c')));
    state.apply_key(&DialogKey::new("h", Some('h')));
    assert_eq!(state.filter(), "ch");
    assert_eq!(state.filtered().len(), 2);
    state.apply_key(&key("backspace"));
    assert_eq!(state.filter(), "c");
}

// ---------------------------------------------------------------------------
// Color picker
// ---------------------------------------------------------------------------

#[test]
fn color_invalid_hex_rejected_and_kept_open() {
    let mut state = ColorPickState::new(Color { r: 1, g: 2, b: 3 });
    state.set_hex("not-a-color");
    assert!(state.confirm().is_none());
    assert!(state.error().is_some());
    assert!(state.outcome().is_none());
}

#[test]
fn color_valid_hex_confirmed() {
    let mut state = ColorPickState::new(Color { r: 0, g: 0, b: 0 });
    state.set_hex("#2b6cb8");
    let outcome = state.confirm().expect("valid hex confirms");
    assert_eq!(outcome, EntryOutcome::Confirmed("#2b6cb8".to_owned()));
    assert_eq!(
        state.selected(),
        Some(Color {
            r: 0x2b,
            g: 0x6c,
            b: 0xb8
        })
    );
}

#[test]
fn color_palette_choose_and_out_of_range() {
    let mut state = ColorPickState::new(Color {
        r: 255,
        g: 255,
        b: 255,
    });
    let picked = state.choose_palette(2).expect("palette index 2");
    assert_eq!(picked.to_hex(), "#c62828");
    assert_eq!(state.hex(), "#c62828");
    assert!(state.choose_palette(99).is_none());
}

#[test]
fn color_escape_cancels() {
    let mut state = ColorPickState::new(Color { r: 1, g: 1, b: 1 });
    let outcome = state.apply_key(&key("escape")).expect("escape cancels");
    assert_eq!(outcome, EntryOutcome::Cancelled);
}

// ---------------------------------------------------------------------------
// Date picker
// ---------------------------------------------------------------------------

#[test]
fn date_leap_year_feb29_valid_only_in_leap_year() {
    let leap = DateSelectState::new(2024, 2, 29);
    assert!(leap.validate().is_ok());

    let common = DateSelectState::new(2023, 2, 29);
    assert!(common.validate().is_err());
}

#[test]
fn date_invalid_month_and_day_rejected() {
    let mut month = DateSelectState::new(2024, 13, 1);
    assert!(month.validate().is_err());
    assert!(month.confirm().is_none());
    assert!(month.error().is_some());

    let mut day = DateSelectState::new(2024, 2, 30);
    assert!(day.validate().is_err());
    assert!(day.confirm().is_none());
}

#[test]
fn date_valid_confirms_iso_text() {
    let mut state = DateSelectState::new(2024, 6, 15);
    let outcome = state.confirm().expect("valid date confirms");
    assert_eq!(outcome, EntryOutcome::Confirmed("2024-06-15".to_owned()));
}

#[test]
fn date_quick_shortcuts_against_injected_today() {
    let today = DateValue::new(2024, 6, 15);
    let mut state = DateSelectState::new(2024, 1, 1);

    state.apply_quick(DateQuick::Today, today);
    assert_eq!(state.date(), today);

    state.apply_quick(DateQuick::Yesterday, today);
    assert_eq!(state.date(), DateValue::new(2024, 6, 14));

    state.apply_quick(DateQuick::Tomorrow, today);
    assert_eq!(state.date(), DateValue::new(2024, 6, 16));
}

#[test]
fn date_month_rollover_add_days() {
    let date = DateValue::new(2024, 2, 28);
    assert_eq!(date.add_days(1), DateValue::new(2024, 2, 29));
    assert_eq!(date.add_days(2), DateValue::new(2024, 3, 1));
    assert_eq!(
        DateValue::new(2024, 1, 1).add_days(-1),
        DateValue::new(2023, 12, 31)
    );
}

#[test]
fn date_escape_cancels() {
    let mut state = DateSelectState::new(2024, 6, 15);
    let outcome = state.apply_key(&key("escape")).expect("escape cancels");
    assert_eq!(outcome, EntryOutcome::Cancelled);
}

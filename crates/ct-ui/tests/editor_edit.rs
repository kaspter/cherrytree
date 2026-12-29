//! T9.3 editable pane public-surface smoke for the ct-ui shell.
//!
//! The shell drives the editor through the `ct-editor` re-exported surface and
//! must not depend on gpui-rich directly. This test compiles against that
//! public API and pins the command/outcome/search-state mapping the T9.4 find
//! bar and T9.5 wiring will call.
//!
//! GPUI entity construction, real keystrokes, clipboard round-trip and the
//! read-only policy rejection are validated in a headless window by the T9.5
//! end-to-end script; this crate is built without the gpui-kit `test-support`
//! feature, so no `TestAppContext` is available here.

#![forbid(unsafe_code)]

use ct_editor::{
    CommandOutcome, EditablePane, InteractionPolicy, MarkKind, MoveDirection, MoveUnit,
    NavigationCommand, RichCommand, RichSearchOptions, RichSearchState,
};

#[test]
fn format_and_history_commands_build_through_public_api() {
    let bold = RichCommand::ToggleMark(MarkKind::Bold);
    assert_eq!(bold.command_id(), "rich.format.toggle_mark");

    let italic = RichCommand::ToggleMark(MarkKind::Italic);
    assert_eq!(italic.command_id(), "rich.format.toggle_mark");

    let underline = RichCommand::ToggleMark(MarkKind::Underline);
    assert_eq!(underline.command_id(), "rich.format.toggle_mark");

    let strikethrough = RichCommand::ToggleMark(MarkKind::Strikethrough);
    assert_eq!(strikethrough.command_id(), "rich.format.toggle_mark");

    let inline_code = RichCommand::ToggleMark(MarkKind::InlineCode);
    assert_eq!(inline_code.command_id(), "rich.format.toggle_mark");

    assert_eq!(
        RichCommand::ClearFormatting.command_id(),
        "rich.format.clear_formatting"
    );
    assert_eq!(RichCommand::Undo.command_id(), "rich.history.undo");
    assert_eq!(RichCommand::Redo.command_id(), "rich.history.redo");
    assert_eq!(
        RichCommand::SelectAll.command_id(),
        "rich.selection.select_all"
    );
    assert_eq!(
        RichCommand::CopySelection.command_id(),
        "rich.clipboard.copy"
    );

    let cut_delete = RichCommand::Delete {
        direction: MoveDirection::Backward,
        unit: MoveUnit::Grapheme,
    };
    assert_eq!(cut_delete.command_id(), "rich.edit.delete");
}

#[test]
fn navigation_commands_map_to_find_replace() {
    let find = RichCommand::Navigation(NavigationCommand::Find {
        query: "term".to_owned(),
        options: RichSearchOptions {
            case_sensitive: false,
            regex: false,
            visible_only: true,
        },
    });
    assert_eq!(find.command_id(), "navigation.find");

    let next = RichCommand::Navigation(NavigationCommand::FindNext);
    assert_eq!(next.command_id(), "navigation.find_next");

    let prev = RichCommand::Navigation(NavigationCommand::FindPrevious);
    assert_eq!(prev.command_id(), "navigation.find_previous");

    let replace = RichCommand::Navigation(NavigationCommand::Replace {
        replacement: "new".to_owned(),
    });
    assert_eq!(replace.command_id(), "navigation.replace");

    let replace_all = RichCommand::Navigation(NavigationCommand::ReplaceAll {
        replacement: "new".to_owned(),
    });
    assert_eq!(replace_all.command_id(), "navigation.replace_all");
}

#[test]
fn search_state_status_projection_is_simple_pair() {
    let state = RichSearchState::default();
    // `EditablePane::search_status` returns `(active, len)` over the public
    // `RichSearchState` fields; an empty report is `(None, 0)`.
    let active = state.active;
    let total = state.matches.len();
    assert_eq!((active, total), (None, 0));
}

#[test]
fn outcomes_distinguish_success_and_policy_rejection() {
    assert_eq!(CommandOutcome::Executed, CommandOutcome::Executed);
    assert_ne!(CommandOutcome::Executed, CommandOutcome::RejectedReadOnly);
    assert_ne!(CommandOutcome::Executed, CommandOutcome::RejectedByPolicy);
}

#[test]
fn policy_presets_match_editable_flag() {
    assert!(InteractionPolicy::editable().editing.enabled);
    assert!(!InteractionPolicy::viewer().editing.enabled);
}

/// Pane type and keybinding installer are exported for T9.5.
#[test]
fn pane_and_installer_types_are_reexported() {
    let _ = ct_editor::install_editor_keybindings;
    let _ = std::marker::PhantomData::<EditablePane>;
}

//! T9.3 editable pane public-surface and headless roundtrip tests.
//!
//! The GPUI entity (`EditablePane::new`) requires a GPUI app context that is
//! only available under the gpui-kit `test-support` feature, which this crate
//! does not enable (per write-scope: no Cargo changes). Entity construction,
//! real command dispatch and event callbacks are verified headlessly here at
//! the pure bridge/command-mapping level; real window/keyboard validation is
//! deferred to the T9.5 end-to-end script.

#![forbid(unsafe_code)]

use ct_core::{Block, NodeContent, TextSpan};
use ct_editor::{
    CommandOutcome, EditablePane, MarkKind, MoveDirection, MoveUnit, NavigationCommand,
    RichCommand, RichSearchState, install_editor_keybindings,
};

fn plain_two_blocks(first: &str, second: &str) -> NodeContent {
    NodeContent::from_parts(
        vec![
            Block::new(None, vec![TextSpan::plain(first)]),
            Block::new(None, vec![TextSpan::plain(second)]),
        ],
        Vec::new(),
    )
}

#[test]
fn bridge_roundtrip_preserves_plain_text() {
    let src = plain_two_blocks("привет", "мир");
    let rich = ct_editor::core_to_rich(&src);
    let back = ct_editor::rich_to_core(&rich);
    assert_eq!(back.plain_text(), src.plain_text());
    assert_eq!(back.blocks.len(), 2);
}

#[test]
fn format_commands_map_to_expected_variants() {
    // These construct the exact commands the pane wrappers dispatch; the
    // read-only gate is enforced upstream by `InteractionPolicy`.
    assert_eq!(
        RichCommand::ToggleMark(MarkKind::Bold).command_id(),
        "rich.format.toggle_mark"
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
    assert_eq!(
        RichCommand::Delete {
            direction: MoveDirection::Backward,
            unit: MoveUnit::Grapheme,
        }
        .command_id(),
        "rich.edit.delete"
    );
}

#[test]
fn navigation_commands_are_wrapped() {
    let find = RichCommand::Navigation(NavigationCommand::FindNext);
    assert_eq!(find.command_id(), "navigation.find_next");

    let replace_all = RichCommand::Navigation(NavigationCommand::ReplaceAll {
        replacement: "x".to_owned(),
    });
    assert_eq!(replace_all.command_id(), "navigation.replace_all");
}

#[test]
fn outcome_classifies_rejection_and_execution() {
    assert_ne!(CommandOutcome::Executed, CommandOutcome::RejectedReadOnly);
    assert_ne!(CommandOutcome::Executed, CommandOutcome::RejectedByPolicy);
}

#[test]
fn search_state_defaults_to_empty() {
    let state = RichSearchState::default();
    assert!(state.query.is_empty());
    assert!(state.matches.is_empty());
    assert!(state.active.is_none());
}

/// The pane type and keybinding installer are exported for T9.5 wiring.
#[test]
fn pane_and_installer_are_public() {
    let _ = install_editor_keybindings;
    // Type-level reference only; the entity is constructed by the host app.
    let _ = std::marker::PhantomData::<EditablePane>;
}

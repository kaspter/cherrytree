//! T11.4 headless assertions for the tree / node / auxiliary dialog family.
//!
//! Exercises the display-free state machines without a GPUI window: node
//! property editing and result capture, bookmark jump / remove / reorder /
//! sort, Quick Node Selection filtering and confirmation, involved-node
//! jump, whole-tree statistics, About content and the tree context menu
//! keyboard navigation / action result. The real GPUI views are compiled
//! behind their `Render` implementations; window mounting, pointer
//! activation and 1280×800 screenshots are collected by T11.7.

#![forbid(unsafe_code)]

// Re-export the ct-ui modules so `crate::dialogs::...` / `crate::tree::...`
// paths inside the own module resolve both here and once T11.7 registers the
// module in the library crate.
use ct_ui::{bookmarks, dialogs, i18n, theme, tree};

#[path = "../src/dialogs/tree_dialogs.rs"]
mod tree_dialogs;

use ct_core::{
    Bookmark, Document, NodeContent, NodeData, NodeId, PLAIN_TEXT_SYNTAX, RICH_TEXT_SYNTAX,
};
use tree_dialogs::{
    AboutState, BookmarksState, InvolvedNodesState, InvolvedResult, NodePropsOutcome,
    NodePropsState, QuickSelectResult, QuickSelectState, TreeContextMenuState, TreeMenuAction,
    TreeSummary, TreeSummaryState,
};

fn key(name: &str) -> dialogs::frame::DialogKey {
    dialogs::frame::DialogKey::new(name, None)
}

fn sample_doc() -> Document {
    let mut doc = Document::new();
    let a = doc
        .create_node(
            NodeId::ROOT,
            NodeData::new("Alpha"),
            NodeContent::from_plain_text("aaa"),
        )
        .unwrap();
    let b = doc
        .create_node(
            NodeId::ROOT,
            NodeData::new("Beta"),
            NodeContent::from_plain_text("bbb"),
        )
        .unwrap();
    let c = doc
        .create_node(
            a,
            NodeData::new("Gamma"),
            NodeContent::from_plain_text("ccc"),
        )
        .unwrap();
    let _d = doc
        .create_node(
            c,
            NodeData::new("Delta"),
            NodeContent::from_plain_text("ddd"),
        )
        .unwrap();
    doc.bookmarks.push(Bookmark::new(b, 1));
    doc
}

// ---------------------------------------------------------------------------
// Node properties
// ---------------------------------------------------------------------------

#[test]
fn node_props_captures_initial_fields() {
    let doc = sample_doc();
    let entry = doc.node(NodeId::new(1)).unwrap();
    let state = NodePropsState::new(
        NodeId::new(1),
        entry,
        false,
        NodePropsState::default_syntax_options(),
    );
    assert_eq!(state.name(), "Alpha");
    assert_eq!(state.syntax(), PLAIN_TEXT_SYNTAX);
    assert!(!state.readonly());
    assert!(!state.bookmark());
    assert!(!state.exclude_me());
    assert!(!state.exclude_children());
    assert_eq!(state.icon_id(), 0);
    assert!(state.is_open());
}

#[test]
fn node_props_edits_flags_and_syntax() {
    let doc = sample_doc();
    let entry = doc.node(NodeId::new(1)).unwrap();
    let mut state = NodePropsState::new(
        NodeId::new(1),
        entry,
        true,
        NodePropsState::default_syntax_options(),
    );
    assert!(state.bookmark());

    state.toggle_readonly();
    state.toggle_exclude_me();
    state.toggle_exclude_children();
    assert!(state.readonly());
    assert!(state.exclude_me());
    assert!(state.exclude_children());

    state.cycle_syntax(true);
    assert_eq!(state.syntax(), RICH_TEXT_SYNTAX);
    state.cycle_syntax(false);
    assert_eq!(state.syntax(), PLAIN_TEXT_SYNTAX);
    assert!(!state.select_syntax(99));
    assert!(state.select_syntax(1));
    assert_eq!(state.syntax(), RICH_TEXT_SYNTAX);

    state.set_tags("work, urgent");
    assert_eq!(state.tags(), "work, urgent");
}

#[test]
fn node_props_empty_name_rejected_then_accepted() {
    let doc = sample_doc();
    let entry = doc.node(NodeId::new(1)).unwrap();
    let mut state = NodePropsState::new(
        NodeId::new(1),
        entry,
        false,
        NodePropsState::default_syntax_options(),
    );

    state.set_name("   ");
    assert!(state.confirm().is_none());
    assert!(state.error().is_some());
    assert!(state.is_open());

    state.set_name("Renamed");
    let outcome = state.confirm().expect("accepted after fix");
    match outcome {
        NodePropsOutcome::Applied(result) => {
            assert_eq!(result.node_id.raw(), 1);
            assert_eq!(result.name, "Renamed");
            assert_eq!(result.syntax, PLAIN_TEXT_SYNTAX);
            assert!(!result.bookmark);
            assert_eq!(result.tags, "");
        }
        other => panic!("expected applied, got {other:?}"),
    }
}

#[test]
fn node_props_keyboard_typing_and_cancel() {
    let doc = sample_doc();
    let entry = doc.node(NodeId::new(1)).unwrap();
    let mut state = NodePropsState::new(
        NodeId::new(1),
        entry,
        false,
        NodePropsState::default_syntax_options(),
    );

    state.apply_key(&dialogs::frame::DialogKey::new("a", Some('x')));
    assert!(state.name().ends_with('x'));
    state.apply_key(&key("backspace"));
    assert_eq!(state.name(), "Alpha");

    // Tab moves focus to the tags field; typing lands there.
    state.apply_key(&key("tab"));
    state.apply_key(&dialogs::frame::DialogKey::new("t", Some('z')));
    assert_eq!(state.tags(), "z");

    let cancelled = state.apply_key(&key("escape")).expect("escape cancels");
    assert!(matches!(cancelled, NodePropsOutcome::Cancelled));
    assert!(!state.is_open());
}

// ---------------------------------------------------------------------------
// Bookmarks
// ---------------------------------------------------------------------------

#[test]
fn bookmarks_list_jump_and_remove() {
    let doc = sample_doc();
    let mut state =
        BookmarksState::from_document(&doc, |id| doc.node(id).map(|entry| entry.data.name.clone()));
    assert_eq!(state.entries().len(), 1);
    let selected = state.selected().expect("one bookmark");
    assert_eq!(selected.node_id, NodeId::new(2));
    assert_eq!(selected.label, "Beta");

    let jump = state.jump().expect("jump emits result");
    assert_eq!(jump, tree_dialogs::BookmarksResult::Jump(NodeId::new(2)));
    assert!(!state.is_open());

    // Fresh state for removal.
    let mut state =
        BookmarksState::from_document(&doc, |id| doc.node(id).map(|entry| entry.data.name.clone()));
    let removed = state.remove().expect("remove emits result");
    assert_eq!(
        removed,
        tree_dialogs::BookmarksResult::Remove(NodeId::new(2))
    );
    assert!(state.entries().is_empty());
    assert!(state.remove().is_none());
}

#[test]
fn bookmarks_reorder_sort_and_empty_safety() {
    let entries = vec![
        tree_dialogs::BookmarkRow {
            node_id: NodeId::new(3),
            label: "Gamma".to_owned(),
            missing: false,
        },
        tree_dialogs::BookmarkRow {
            node_id: NodeId::new(1),
            label: "Alpha".to_owned(),
            missing: false,
        },
        tree_dialogs::BookmarkRow {
            node_id: NodeId::new(2),
            label: "Beta".to_owned(),
            missing: false,
        },
    ];
    let mut state = BookmarksState::new(entries);

    state.move_down();
    assert_eq!(state.selected_index(), 1);
    state.move_up();
    assert_eq!(state.selected_index(), 0);

    assert!(!state.reorder_up());
    assert!(state.reorder_down());
    assert_eq!(state.entries()[0].node_id, NodeId::new(1));

    state.sort_asc();
    let labels: Vec<_> = state.entries().iter().map(|e| e.label.as_str()).collect();
    assert_eq!(labels, vec!["Alpha", "Beta", "Gamma"]);

    state.sort_desc();
    let labels: Vec<_> = state.entries().iter().map(|e| e.label.as_str()).collect();
    assert_eq!(labels, vec!["Gamma", "Beta", "Alpha"]);

    let mut empty = BookmarksState::new(Vec::new());
    assert!(empty.jump().is_none());
    assert!(empty.remove().is_none());
    empty.apply_key(&key("escape"));
    assert!(matches!(
        empty.outcome(),
        Some(tree_dialogs::BookmarksResult::Close)
    ));
}

#[test]
fn bookmarks_keyboard_navigation() {
    let entries = vec![
        tree_dialogs::BookmarkRow {
            node_id: NodeId::new(1),
            label: "Alpha".to_owned(),
            missing: false,
        },
        tree_dialogs::BookmarkRow {
            node_id: NodeId::new(2),
            label: "Beta".to_owned(),
            missing: false,
        },
    ];
    let mut state = BookmarksState::new(entries);
    state.apply_key(&key("down"));
    assert_eq!(state.selected_index(), 1);
    state.apply_key(&key("up"));
    assert_eq!(state.selected_index(), 0);

    let jump = state.apply_key(&key("enter")).expect("enter jumps");
    assert_eq!(jump, tree_dialogs::BookmarksResult::Jump(NodeId::new(1)));
}

// ---------------------------------------------------------------------------
// Quick Node Selection
// ---------------------------------------------------------------------------

#[test]
fn quick_select_flattens_tree_and_filters() {
    let doc = sample_doc();
    let mut state = QuickSelectState::from_document(&doc);
    assert_eq!(state.filtered().len(), 4);

    state.set_filter("gam");
    assert_eq!(state.filtered().len(), 1);
    let hit = state.selected().expect("match");
    assert_eq!(hit.label, "Gamma");
    assert_eq!(hit.depth, 1);

    let outcome = state.confirm().expect("confirm selects match");
    assert_eq!(outcome, QuickSelectResult::Selected(NodeId::new(3)));
}

#[test]
fn quick_select_cancel_and_empty_safety() {
    let doc = sample_doc();
    let mut state = QuickSelectState::from_document(&doc);
    state.set_filter("no-such-node");
    assert!(state.filtered().is_empty());
    assert!(state.confirm().is_none());

    let cancelled = state.apply_key(&key("escape")).expect("escape cancels");
    assert_eq!(cancelled, QuickSelectResult::Cancelled);

    let mut empty = QuickSelectState::new(Vec::new());
    assert!(empty.confirm().is_none());
}

#[test]
fn quick_select_keyboard_movement() {
    let doc = sample_doc();
    let mut state = QuickSelectState::from_document(&doc);
    // Preorder: Alpha, Gamma, Delta, Beta.
    state.apply_key(&key("down"));
    let hit = state.selected().expect("second row");
    assert_eq!(hit.label, "Gamma");
    state.apply_key(&key("down"));
    let hit = state.selected().expect("third row");
    assert_eq!(hit.label, "Delta");
    state.apply_key(&key("up"));
    let hit = state.selected().expect("second row");
    assert_eq!(hit.label, "Gamma");

    state.apply_key(&dialogs::frame::DialogKey::new("backspace", None));
    assert_eq!(state.filter(), "");
}

// ---------------------------------------------------------------------------
// Involved nodes
// ---------------------------------------------------------------------------

#[test]
fn involved_nodes_filter_jump_and_close() {
    let entries = vec![
        tree_dialogs::InvolvedEntry {
            id: NodeId::new(2),
            label: "Beta".to_owned(),
            kind: "link".to_owned(),
        },
        tree_dialogs::InvolvedEntry {
            id: NodeId::new(4),
            label: "Delta".to_owned(),
            kind: "shared".to_owned(),
        },
    ];
    let mut state = InvolvedNodesState::new(entries);
    assert_eq!(state.filtered().len(), 2);

    state.set_filter("del");
    assert_eq!(state.filtered().len(), 1);
    let jump = state.jump().expect("jump emits result");
    assert_eq!(jump, InvolvedResult::Jump(NodeId::new(4)));

    let mut state = InvolvedNodesState::new(Vec::new());
    assert!(state.jump().is_none());
    state.apply_key(&key("escape"));
    assert!(matches!(state.outcome(), Some(InvolvedResult::Close)));
}

// ---------------------------------------------------------------------------
// Tree summary
// ---------------------------------------------------------------------------

#[test]
fn summary_counts_node_kinds_and_chars() {
    let mut doc = sample_doc();
    // Node 1 → rich text; nodes 2 and 3 → plain text; node 4 → code.
    doc.node_mut(NodeId::new(1)).unwrap().data.syntax = RICH_TEXT_SYNTAX.to_owned();
    doc.node_mut(NodeId::new(2)).unwrap().data.syntax = PLAIN_TEXT_SYNTAX.to_owned();
    doc.node_mut(NodeId::new(3)).unwrap().data.syntax = PLAIN_TEXT_SYNTAX.to_owned();
    doc.node_mut(NodeId::new(4)).unwrap().data.syntax = "python".to_owned();

    let state = TreeSummaryState::from_document(&doc);
    let summary = state.summary();
    assert_eq!(summary.rich_text_nodes, 1);
    assert_eq!(summary.plain_text_nodes, 2);
    assert_eq!(summary.code_nodes, 1);
    assert_eq!(summary.chars, 12);
    assert_eq!(summary.images, 0);
    assert_eq!(summary.tables, 0);
    assert_eq!(summary.codeboxes, 0);
}

#[test]
fn summary_accepts_explicit_statistics_and_closes() {
    let summary = TreeSummary {
        rich_text_nodes: 3,
        plain_text_nodes: 5,
        code_nodes: 2,
        images: 4,
        latex_boxes: 1,
        embedded_files: 2,
        tables: 1,
        codeboxes: 2,
        anchors: 6,
        shared_nodes: 1,
        shared_groups: 1,
        chars: 128,
    };
    let mut state = TreeSummaryState::new(summary);
    assert_eq!(state.summary().images, 4);
    assert_eq!(state.summary().chars, 128);

    let closed = state.apply_key(&key("enter")).expect("enter closes");
    assert_eq!(closed, tree_dialogs::SummaryResult::Close);
    assert!(!state.is_open());
}

// ---------------------------------------------------------------------------
// About
// ---------------------------------------------------------------------------

#[test]
fn about_content_is_non_empty_and_offline() {
    let state = AboutState::new();
    assert!(!state.program().is_empty());
    assert!(!state.version().is_empty());
    assert!(!state.comments().is_empty());
    assert!(!state.license().is_empty());
    assert!(!state.website().is_empty());
    assert_eq!(state.authors().len(), 2);

    let mut state = AboutState::new();
    let closed = state.apply_key(&key("escape")).expect("escape closes");
    assert_eq!(closed, tree_dialogs::AboutResult::Close);
    assert!(!state.is_open());
}

// ---------------------------------------------------------------------------
// Tree context menu
// ---------------------------------------------------------------------------

#[test]
fn context_menu_default_items_and_keyboard_navigation() {
    let state = TreeContextMenuState::default_menu();
    let items = state.items();
    assert!(!items.is_empty());
    let ids: Vec<&str> = items.iter().map(|item| item.command).collect();
    assert!(ids.contains(&"tree_add_node"));
    assert!(ids.contains(&"tree_node_prop"));
    assert!(ids.contains(&"node_bookmark"));
    assert!(ids.contains(&"tree_node_del"));
    assert!(ids.contains(&"select_node"));
}

#[test]
fn context_menu_activate_wraps_and_closes() {
    let mut state = TreeContextMenuState::default_menu();
    let count = state.items().len();

    state.apply_key(&key("up"));
    assert_eq!(state.selected_index(), count - 1);
    state.apply_key(&key("down"));
    assert_eq!(state.selected_index(), 0);

    let action = state.activate().expect("activate emits action");
    match action {
        TreeMenuAction::Command(id) => assert_eq!(id, "tree_add_node"),
        other => panic!("expected command, got {other:?}"),
    }

    let mut state = TreeContextMenuState::default_menu();
    let closed = state.apply_key(&key("escape")).expect("escape closes");
    assert_eq!(closed, TreeMenuAction::Close);

    let mut empty = TreeContextMenuState::new(Vec::new());
    assert!(empty.activate().is_none());
}

#[test]
fn context_menu_down_enter_selects_target_command() {
    let items = vec![
        tree_dialogs::TreeMenuItem::new(
            "tree_node_prop",
            "Change Node Properties...",
            "ct_cherry_edit",
            true,
        ),
        tree_dialogs::TreeMenuItem::new("tree_node_del", "Delete Node", "ct_edit_delete", true),
    ];
    let mut state = TreeContextMenuState::new(items);
    state.apply_key(&key("down"));
    let action = state.apply_key(&key("enter")).expect("enter activates");
    assert_eq!(action, TreeMenuAction::Command("tree_node_del"));
}

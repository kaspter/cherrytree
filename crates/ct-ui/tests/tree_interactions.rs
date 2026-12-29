//! T9.2 tree sidebar interactions: display-free integration tests.
//!
//! Covers the display-free ops layer (`apply_tree_op`), the name/tag filter
//! projection, the pure key-mapping and drop-position helpers, and the
//! headless-constructible view state. No GPUI entity, window or real mouse /
//! DnD gesture is driven here; those render/gesture paths are covered at
//! compile time and by the T9.5 real-window verification (spec m9-tree-edit
//! §4.1, tree-sidebar.md §4.2/§6/§7).

#![forbid(unsafe_code)]

use std::sync::Arc;

use ct_core::{Bookmark, Document, NodeContent, NodeData, NodeId};
use ct_ui::theme::ShellColors;
use ct_ui::tree::{
    DndError, DropPosition, RenameKey, TreeFilter, TreeIconConfig, TreeOp, TreeOpContext,
    TreeOpError, TreeView, apply_tree_op, drop_position_at, first_match, map_rename_key,
    map_tree_key, match_count, visible_rows_filtered,
};
use gpui_kit::{Keystroke, Modifiers};

struct Sample {
    doc: Document,
    a: NodeId,
    b: NodeId,
    c: NodeId,
    d: NodeId,
}

/// Tree:
///
/// ```text
/// ROOT
/// ├─ Alpha (a)
/// │  └─ ChildOne (c) [tags: work, urgent]
/// │     └─ Deep (d)
/// └─ Beta (b)
/// ```
fn sample() -> Sample {
    let mut doc = Document::new();
    let a = doc
        .create_node(NodeId::ROOT, NodeData::new("Alpha"), NodeContent::default())
        .unwrap();
    let b = doc
        .create_node(NodeId::ROOT, NodeData::new("Beta"), NodeContent::default())
        .unwrap();
    let c = doc
        .create_node(a, NodeData::new("ChildOne"), NodeContent::default())
        .unwrap();
    let d = doc
        .create_node(c, NodeData::new("Deep"), NodeContent::default())
        .unwrap();
    doc.node_mut(c).unwrap().data.tags = "work, urgent".to_string();
    Sample { doc, a, b, c, d }
}

fn key(key: &str) -> Keystroke {
    Keystroke {
        key: key.to_string(),
        key_char: None,
        modifiers: Modifiers::default(),
    }
}

fn ctrl_key(key: &str) -> Keystroke {
    Keystroke {
        key: key.to_string(),
        key_char: None,
        modifiers: Modifiers {
            control: true,
            ..Modifiers::default()
        },
    }
}

// ---------------------------------------------------------------------------
// Ops: add child / sibling
// ---------------------------------------------------------------------------

#[test]
fn add_child_appends_last_child_with_unique_name() {
    let mut sample = sample();
    let result = apply_tree_op(
        &mut sample.doc,
        &TreeOp::AddChild { target: sample.a },
        &TreeOpContext::default(),
    )
    .unwrap();
    let created = result.created.expect("create returns the new node id");
    let kids = sample.doc.tree.children_of(sample.a).unwrap().to_vec();
    assert_eq!(kids, vec![sample.c, created]);
    assert_eq!(sample.doc.node(created).unwrap().data.name, "New Node");
    assert_eq!(result.suggested_cursor, Some(created));
}

#[test]
fn add_child_rejects_readonly_target() {
    let mut sample = sample();
    sample.doc.node_mut(sample.a).unwrap().data.is_readonly = true;
    let error = apply_tree_op(
        &mut sample.doc,
        &TreeOp::AddChild { target: sample.a },
        &TreeOpContext::default(),
    )
    .unwrap_err();
    assert!(matches!(error, TreeOpError::ReadOnly(id) if id == sample.a));
    assert!(
        sample
            .doc
            .tree
            .children_of(sample.a)
            .unwrap()
            .contains(&sample.c)
    );
}

#[test]
fn add_sibling_inserts_after_target() {
    let mut sample = sample();
    let result = apply_tree_op(
        &mut sample.doc,
        &TreeOp::AddSibling { target: sample.b },
        &TreeOpContext::default(),
    )
    .unwrap();
    let created = result.created.unwrap();
    let root_kids = sample.doc.tree.children_of(NodeId::ROOT).unwrap().to_vec();
    assert_eq!(root_kids, vec![sample.a, sample.b, created]);
}

#[test]
fn add_sibling_rejects_readonly_target() {
    let mut sample = sample();
    sample.doc.node_mut(sample.b).unwrap().data.is_readonly = true;
    let error = apply_tree_op(
        &mut sample.doc,
        &TreeOp::AddSibling { target: sample.b },
        &TreeOpContext::default(),
    )
    .unwrap_err();
    assert!(matches!(error, TreeOpError::ReadOnly(_)));
}

// ---------------------------------------------------------------------------
// Ops: rename
// ---------------------------------------------------------------------------

#[test]
fn rename_updates_existing_node() {
    let mut sample = sample();
    apply_tree_op(
        &mut sample.doc,
        &TreeOp::Rename {
            id: sample.b,
            name: "Beta Two".to_string(),
        },
        &TreeOpContext::default(),
    )
    .unwrap();
    assert_eq!(sample.doc.node(sample.b).unwrap().data.name, "Beta Two");
}

#[test]
fn rename_rejects_blank_name() {
    let mut sample = sample();
    let error = apply_tree_op(
        &mut sample.doc,
        &TreeOp::Rename {
            id: sample.b,
            name: "   ".to_string(),
        },
        &TreeOpContext::default(),
    )
    .unwrap_err();
    assert!(matches!(error, TreeOpError::EmptyName));
}

#[test]
fn rename_rejects_readonly_node() {
    let mut sample = sample();
    sample.doc.node_mut(sample.b).unwrap().data.is_readonly = true;
    let error = apply_tree_op(
        &mut sample.doc,
        &TreeOp::Rename {
            id: sample.b,
            name: "Blocked".to_string(),
        },
        &TreeOpContext::default(),
    )
    .unwrap_err();
    assert!(matches!(error, TreeOpError::ReadOnly(_)));
}

#[test]
fn rename_rejects_shared_master_shadow() {
    let mut sample = sample();
    let mirror = sample
        .doc
        .create_node(sample.b, NodeData::new("Mirror"), NodeContent::default())
        .unwrap();
    sample.doc.node_mut(mirror).unwrap().shared_master_id = Some(sample.a);
    let error = apply_tree_op(
        &mut sample.doc,
        &TreeOp::Rename {
            id: mirror,
            name: "Renamed".to_string(),
        },
        &TreeOpContext::default(),
    )
    .unwrap_err();
    assert!(matches!(error, TreeOpError::SharedMaster(_)));
}

#[test]
fn rename_rejects_missing_node() {
    let mut sample = sample();
    let error = apply_tree_op(
        &mut sample.doc,
        &TreeOp::Rename {
            id: NodeId::new(9_999_999),
            name: "Ghost".to_string(),
        },
        &TreeOpContext::default(),
    )
    .unwrap_err();
    assert!(matches!(error, TreeOpError::NodeNotFound(_)));
}

// ---------------------------------------------------------------------------
// Ops: delete
// ---------------------------------------------------------------------------

#[test]
fn delete_crops_to_roots_and_cleans_bookmarks() {
    let mut sample = sample();
    sample.doc.bookmarks.push(Bookmark::new(sample.c, 1));
    sample.doc.bookmarks.push(Bookmark::new(sample.b, 2));

    let result = apply_tree_op(
        &mut sample.doc,
        &TreeOp::Delete {
            ids: vec![sample.a, sample.c],
        },
        &TreeOpContext::default(),
    )
    .unwrap();

    // The parent root removes the whole subtree; the child selection is cropped.
    assert!(sample.doc.node(sample.a).is_none());
    assert!(sample.doc.node(sample.c).is_none());
    assert!(sample.doc.node(sample.d).is_none());
    assert!(sample.doc.node(sample.b).is_some());
    assert!(result.affected.contains(&sample.a));

    // Bookmarks that referenced deleted nodes are dropped; the surviving one stays.
    assert_eq!(sample.doc.bookmarks.len(), 1);
    assert_eq!(sample.doc.bookmarks[0].node_id, sample.b);
}

#[test]
fn delete_is_atomic_when_a_root_is_readonly() {
    let mut sample = sample();
    sample.doc.node_mut(sample.a).unwrap().data.is_readonly = true;
    let error = apply_tree_op(
        &mut sample.doc,
        &TreeOp::Delete {
            ids: vec![sample.a, sample.b],
        },
        &TreeOpContext::default(),
    )
    .unwrap_err();
    assert!(matches!(error, TreeOpError::ReadOnly(id) if id == sample.a));
    assert!(sample.doc.node(sample.b).is_some());
}

#[test]
fn delete_suggests_next_sibling_cursor() {
    let mut sample = sample();
    let result = apply_tree_op(
        &mut sample.doc,
        &TreeOp::Delete {
            ids: vec![sample.a],
        },
        &TreeOpContext::default(),
    )
    .unwrap();
    assert_eq!(result.suggested_cursor, Some(sample.b));
}

// ---------------------------------------------------------------------------
// Ops: sibling move / indent / outdent
// ---------------------------------------------------------------------------

#[test]
fn move_up_down_swaps_adjacent_siblings() {
    let mut sample = sample();
    apply_tree_op(
        &mut sample.doc,
        &TreeOp::MoveUp { id: sample.b },
        &TreeOpContext::default(),
    )
    .unwrap();
    assert_eq!(
        sample.doc.tree.children_of(NodeId::ROOT).unwrap().to_vec(),
        vec![sample.b, sample.a]
    );

    apply_tree_op(
        &mut sample.doc,
        &TreeOp::MoveDown { id: sample.b },
        &TreeOpContext::default(),
    )
    .unwrap();
    assert_eq!(
        sample.doc.tree.children_of(NodeId::ROOT).unwrap().to_vec(),
        vec![sample.a, sample.b]
    );
}

#[test]
fn indent_moves_under_previous_sibling() {
    let mut sample = sample();
    apply_tree_op(
        &mut sample.doc,
        &TreeOp::Indent { id: sample.b },
        &TreeOpContext::default(),
    )
    .unwrap();
    assert_eq!(
        sample.doc.tree.children_of(NodeId::ROOT).unwrap().to_vec(),
        vec![sample.a]
    );
    assert_eq!(
        sample.doc.tree.children_of(sample.a).unwrap().to_vec(),
        vec![sample.c, sample.b]
    );
}

#[test]
fn indent_rejects_first_sibling() {
    let mut sample = sample();
    let error = apply_tree_op(
        &mut sample.doc,
        &TreeOp::Indent { id: sample.a },
        &TreeOpContext::default(),
    )
    .unwrap_err();
    assert!(matches!(error, TreeOpError::CannotIndent));
}

#[test]
fn outdent_moves_below_parent() {
    let mut sample = sample();
    apply_tree_op(
        &mut sample.doc,
        &TreeOp::Outdent { id: sample.c },
        &TreeOpContext::default(),
    )
    .unwrap();
    assert_eq!(
        sample.doc.tree.children_of(NodeId::ROOT).unwrap().to_vec(),
        vec![sample.a, sample.c, sample.b]
    );
    // The whole subtree follows c; a keeps no remaining child.
    assert!(sample.doc.tree.children_of(sample.a).unwrap().is_empty());
    assert_eq!(
        sample.doc.tree.children_of(sample.c).unwrap().to_vec(),
        vec![sample.d]
    );
}

#[test]
fn outdent_rejects_root_child() {
    let mut sample = sample();
    let error = apply_tree_op(
        &mut sample.doc,
        &TreeOp::Outdent { id: sample.a },
        &TreeOpContext::default(),
    )
    .unwrap_err();
    assert!(matches!(error, TreeOpError::CannotOutdent));
}

// ---------------------------------------------------------------------------
// Ops: drop
// ---------------------------------------------------------------------------

#[test]
fn drop_into_makes_source_a_last_child() {
    let mut sample = sample();
    apply_tree_op(
        &mut sample.doc,
        &TreeOp::Drop {
            source: vec![sample.b],
            target: sample.a,
            position: DropPosition::Into,
            keep_focus: false,
        },
        &TreeOpContext::default(),
    )
    .unwrap();
    assert_eq!(
        sample.doc.tree.children_of(sample.a).unwrap().to_vec(),
        vec![sample.c, sample.b]
    );
}

#[test]
fn drop_before_inserts_sibling_before_target() {
    let mut sample = sample();
    apply_tree_op(
        &mut sample.doc,
        &TreeOp::Drop {
            source: vec![sample.b],
            target: sample.a,
            position: DropPosition::Before,
            keep_focus: false,
        },
        &TreeOpContext::default(),
    )
    .unwrap();
    assert_eq!(
        sample.doc.tree.children_of(NodeId::ROOT).unwrap().to_vec(),
        vec![sample.b, sample.a]
    );
}

#[test]
fn drop_self_is_rejected() {
    let mut sample = sample();
    let error = apply_tree_op(
        &mut sample.doc,
        &TreeOp::Drop {
            source: vec![sample.b],
            target: sample.b,
            position: DropPosition::Before,
            keep_focus: false,
        },
        &TreeOpContext::default(),
    )
    .unwrap_err();
    assert!(matches!(error, TreeOpError::Dnd(DndError::TargetInMoveSet)));
}

#[test]
fn drop_ancestor_cycle_is_rejected() {
    let mut sample = sample();
    let error = apply_tree_op(
        &mut sample.doc,
        &TreeOp::Drop {
            source: vec![sample.a],
            target: sample.c,
            position: DropPosition::Into,
            keep_focus: false,
        },
        &TreeOpContext::default(),
    )
    .unwrap_err();
    assert!(matches!(error, TreeOpError::Dnd(DndError::Cycle)));
}

// ---------------------------------------------------------------------------
// Ops: bookmark
// ---------------------------------------------------------------------------

#[test]
fn toggle_bookmark_adds_then_removes() {
    let mut sample = sample();
    let on = apply_tree_op(
        &mut sample.doc,
        &TreeOp::ToggleBookmark { id: sample.b },
        &TreeOpContext::default(),
    )
    .unwrap();
    assert_eq!(on.bookmark_state, Some(true));
    assert_eq!(sample.doc.bookmarks.len(), 1);
    assert_eq!(sample.doc.bookmarks[0].sequence, 1);

    let off = apply_tree_op(
        &mut sample.doc,
        &TreeOp::ToggleBookmark { id: sample.b },
        &TreeOpContext::default(),
    )
    .unwrap();
    assert_eq!(off.bookmark_state, Some(false));
    assert!(sample.doc.bookmarks.is_empty());
}

// ---------------------------------------------------------------------------
// Filter projection
// ---------------------------------------------------------------------------

#[test]
fn filter_matches_name_case_insensitively() {
    let sample = sample();
    let filter = TreeFilter::new("ALPHA");
    assert_eq!(match_count(&sample.doc, &filter), 1);
    assert_eq!(first_match(&sample.doc, &filter), Some(sample.a));
}

#[test]
fn filter_matches_tag_tokens() {
    let sample = sample();
    let filter = TreeFilter::new("urgent");
    assert_eq!(match_count(&sample.doc, &filter), 1);
    assert_eq!(first_match(&sample.doc, &filter), Some(sample.c));
}

#[test]
fn filter_keeps_match_and_ancestor_chain() {
    let sample = sample();
    let filter = TreeFilter::new("child");
    let rows = visible_rows_filtered(
        &sample.doc,
        &Default::default(),
        &filter,
        &TreeIconConfig::default(),
    );
    let names: Vec<_> = rows.iter().map(|row| row.name.clone()).collect();
    assert_eq!(names, vec!["Alpha", "ChildOne"]);
}

#[test]
fn empty_filter_delegates_to_plain_projection() {
    let sample = sample();
    let filter = TreeFilter::new("   ");
    let rows = visible_rows_filtered(
        &sample.doc,
        &Default::default(),
        &filter,
        &TreeIconConfig::default(),
    );
    let names: Vec<_> = rows.iter().map(|row| row.name.clone()).collect();
    assert_eq!(names, vec!["Alpha", "Beta"]);
}

// ---------------------------------------------------------------------------
// Headless view state
// ---------------------------------------------------------------------------

#[test]
fn view_starts_empty_selection_and_filter() {
    let sample = sample();
    let view = TreeView::new(
        Arc::new(sample.doc),
        TreeIconConfig::default(),
        ShellColors::default(),
    );
    assert!(view.cursor_node().is_none());
    assert!(view.selected_nodes().is_empty());
    assert!(view.filter().is_empty());
    assert_eq!(view.visible_rows().len(), 2);
}

// ---------------------------------------------------------------------------
// Pure key / drop-position mapping
// ---------------------------------------------------------------------------

#[test]
fn map_tree_key_maps_navigation_and_editing_keys() {
    use ct_ui::tree::TreeKeyCommand;
    assert_eq!(map_tree_key(&key("up")), Some(TreeKeyCommand::MoveUp));
    assert_eq!(map_tree_key(&key("down")), Some(TreeKeyCommand::MoveDown));
    assert_eq!(map_tree_key(&key("left")), Some(TreeKeyCommand::MoveLeft));
    assert_eq!(map_tree_key(&key("right")), Some(TreeKeyCommand::MoveRight));
    assert_eq!(map_tree_key(&key("home")), Some(TreeKeyCommand::Home));
    assert_eq!(map_tree_key(&key("end")), Some(TreeKeyCommand::End));
    assert_eq!(map_tree_key(&key("enter")), Some(TreeKeyCommand::Activate));
    assert_eq!(map_tree_key(&key("f2")), Some(TreeKeyCommand::BeginRename));
    assert_eq!(
        map_tree_key(&key("escape")),
        Some(TreeKeyCommand::ClearFilter)
    );
}

#[test]
fn map_tree_key_ignores_modifier_chords() {
    assert_eq!(map_tree_key(&ctrl_key("up")), None);
    assert_eq!(map_tree_key(&key("x")), None);
}

#[test]
fn map_rename_key_classifies_input() {
    assert_eq!(map_rename_key(&key("escape")), RenameKey::Cancel);
    assert_eq!(map_rename_key(&key("enter")), RenameKey::Commit);
    assert_eq!(map_rename_key(&key("backspace")), RenameKey::Backspace);
    let typed = Keystroke {
        key: "a".to_string(),
        key_char: Some("a".to_string()),
        modifiers: Modifiers::default(),
    };
    assert_eq!(map_rename_key(&typed), RenameKey::Insert('a'));
    assert_eq!(map_rename_key(&key("up")), RenameKey::Other);
}

#[test]
fn drop_position_thirds() {
    assert_eq!(drop_position_at(0.1), DropPosition::Before);
    assert_eq!(drop_position_at(0.5), DropPosition::Into);
    assert_eq!(drop_position_at(0.9), DropPosition::After);
}

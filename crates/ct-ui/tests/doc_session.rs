//! T9.5 mutable document session public-surface smoke (display-free).
//!
//! The shell drives the session through `ct_ui::doc_session::DocSession`; this
//! test pins the public API the T9.5 shell wiring calls: attach/select,
//! write-back dirty tracking, 1-based to 0-based caret projection and tree
//! operation cursor follow-up. No GPUI entity is constructed here (the crate is
//! built without the gpui-kit `test-support` feature).

#![forbid(unsafe_code)]

use ct_core::{Document, NodeContent, NodeData, NodeId};
use ct_ui::doc_session::DocSession;
use ct_ui::statusbar::CursorPos;
use ct_ui::tree::ops::TreeOp;
use ct_ui::tree::{TreeFilter, first_match};

fn sample_document() -> ct_core::Document {
    let mut doc = ct_core::Document::new();
    let root = doc
        .create_node(NodeId::ROOT, NodeData::new("Root"), NodeContent::default())
        .expect("root");
    let child = doc
        .create_node(root, NodeData::new("Child"), NodeContent::default())
        .expect("child");
    let sibling = doc
        .create_node(root, NodeData::new("Sibling"), NodeContent::default())
        .expect("sibling");
    let _ = child;
    let _ = sibling;
    doc
}

#[test]
fn session_attach_selects_first_preorder_and_stays_clean() {
    let mut session = DocSession::new(None);
    assert!(session.document().is_none());
    let root = session.attach(sample_document()).expect("root selected");
    assert_eq!(session.selected(), Some(root));
    assert!(!session.is_dirty());
    assert!(session.cursor().is_none());
}

#[test]
fn write_back_content_marks_dirty_then_save_clears() {
    let mut session = DocSession::new(Some(sample_document()));
    let id = session.selected().expect("selected");
    session
        .write_back_content(id, NodeContent::default())
        .expect("write back");
    assert!(session.is_dirty());
    session.mark_saved();
    assert!(!session.is_dirty());
}

#[test]
fn caret_is_projected_to_zero_based() {
    let mut session = DocSession::new(Some(sample_document()));
    session.set_cursor_1based(Some((1, 1)));
    assert_eq!(session.cursor(), Some(CursorPos { row: 0, col: 0 }));
    session.set_cursor_1based(Some((4, 9)));
    assert_eq!(session.cursor(), Some(CursorPos { row: 3, col: 8 }));
    session.set_cursor_1based(None);
    assert!(session.cursor().is_none());
}

#[test]
fn add_child_op_follows_created_cursor_and_marks_dirty() {
    let mut session = DocSession::new(Some(sample_document()));
    let root = session.selected().expect("root");
    let result = session
        .apply_tree_op(&TreeOp::AddChild { target: root })
        .expect("add child");
    assert_eq!(session.selected(), result.created);
    assert!(session.is_dirty());
}

#[test]
fn select_rejects_unknown_node_id() {
    let mut session = DocSession::new(Some(sample_document()));
    session.select(Some(NodeId::new(999_999)));
    assert_eq!(session.selected(), None);
}

#[test]
fn session_documents_are_compatible_with_tree_ops() {
    let mut session = DocSession::new(Some(sample_document()));
    let root = session.selected().expect("root");
    let op = TreeOp::Rename {
        id: root,
        name: "Renamed".to_string(),
    };
    session.apply_tree_op(&op).expect("rename applies");
    let entry = session.document().expect("doc").node(root).expect("entry");
    assert_eq!(entry.data.name, "Renamed");
}

#[test]
fn t95_find_command_ids_resolve_to_actions() {
    use ct_ui::find_dialog::action_for_command;
    for id in [
        "find_in_node",
        "find_in_allnodes",
        "find_in_node_names",
        "find_iter_fw",
        "find_iter_bw",
        "replace_in_node",
        "replace_in_allnodes",
        "replace_iter_fw",
    ] {
        assert!(
            action_for_command(id).is_some(),
            "find action missing for {id}"
        );
    }
}

#[test]
fn t95_tree_and_editor_commands_are_ready() {
    use ct_ui::wiring::READY_IDS;
    for id in [
        "tree_add_node",
        "tree_add_subnode",
        "tree_node_prop",
        "tree_node_del",
        "tree_node_up",
        "tree_node_down",
        "tree_node_left",
        "tree_node_right",
        "node_bookmark",
        "node_unbookmark",
        "act_undo",
        "act_redo",
        "cut_plain",
        "copy_plain",
        "paste_plain",
        "del_row",
        "fmt_bold",
        "fmt_italic",
        "fmt_underline",
        "fmt_strikethrough",
        "fmt_monospace",
        "fmt_rm",
        "toggle_focus_tree_text",
    ] {
        assert!(READY_IDS.contains(&id), "ready id missing: {id}");
    }
}

/// Document with two named siblings used by the locate filter tests.
fn locate_document() -> (Document, NodeId, NodeId) {
    let mut doc = Document::new();
    let root = doc
        .create_node(NodeId::ROOT, NodeData::new("Root"), NodeContent::default())
        .expect("root");
    let alpha = doc
        .create_node(root, NodeData::new("Alpha"), NodeContent::default())
        .expect("alpha");
    let beta = doc
        .create_node(root, NodeData::new("Beta"), NodeContent::default())
        .expect("beta");
    (doc, alpha, beta)
}

#[test]
fn locate_first_match_switches_session_to_filtered_node() {
    let (doc, _alpha, beta) = locate_document();
    let filter = TreeFilter::new("beta");
    // The locate host applies the tree filter, then selects the first match
    // along the same path as a tree click; the session selection follows that
    // node and the right-hand pane re-renders it.
    let first = first_match(&doc, &filter).expect("beta matches");
    assert_eq!(first, beta);
    let mut session = DocSession::new(Some(doc));
    session.select(Some(first));
    assert_eq!(session.selected(), Some(beta));
}

#[test]
fn locate_empty_filter_has_no_first_match() {
    let (doc, _, _) = locate_document();
    assert!(first_match(&doc, &TreeFilter::new("")).is_none());
}

//! T4.2 tree sidebar: public pure-logic integration tests (display-free).
//!
//! Exercises the public `ct_ui::tree` surface: row projection over the core
//! document, selection model (plain / Ctrl / Shift / roots), drag-and-drop
//! resolution and stock icon resolution. No GPUI entity or window is
//! constructed here; the view layer is covered by the Xvfb smoke script.

#![forbid(unsafe_code)]

use ct_core::{Bookmark, Document, NodeContent, NodeData, NodeId};
use ct_ui::tree::{
    DndError, DropIntent, DropPosition, NodeIconMode, TreeIconConfig, aux_icon, icon_bytes,
    moving_roots, primary_icon, resolve_drop, visible_rows,
};

fn sample_doc() -> Document {
    let mut doc = Document::new();
    let a = doc
        .create_node(
            NodeId::ROOT,
            NodeData::new("A"),
            NodeContent::from_plain_text("a"),
        )
        .unwrap();
    let b = doc
        .create_node(
            NodeId::ROOT,
            NodeData::new("B"),
            NodeContent::from_plain_text("b"),
        )
        .unwrap();
    let c = doc
        .create_node(a, NodeData::new("C"), NodeContent::from_plain_text("c"))
        .unwrap();
    let _d = doc
        .create_node(c, NodeData::new("D"), NodeContent::from_plain_text("d"))
        .unwrap();
    doc.bookmarks.push(Bookmark::new(b, 1));
    doc
}

#[test]
fn collapsed_projection_shows_top_level_only() {
    let doc = sample_doc();
    let rows = visible_rows(&doc, &Default::default(), &TreeIconConfig::default());
    let names: Vec<_> = rows.iter().map(|row| row.name.clone()).collect();
    assert_eq!(names, vec!["A", "B"]);
    assert!(rows[0].has_children);
    assert!(!rows[1].has_children);
}

#[test]
fn expanded_projection_follows_preorder() {
    let doc = sample_doc();
    let expanded: std::collections::HashSet<NodeId> =
        [NodeId::new(1), NodeId::new(3)].into_iter().collect();
    let rows = visible_rows(&doc, &expanded, &TreeIconConfig::default());
    let names: Vec<_> = rows.iter().map(|row| row.name.clone()).collect();
    assert_eq!(names, vec!["A", "C", "D", "B"]);
    assert_eq!(rows[1].depth, 1);
    assert_eq!(rows[2].depth, 2);
}

#[test]
fn bookmarked_and_readonly_flags_project_to_aux_icon() {
    let mut doc = sample_doc();
    doc.node_mut(NodeId::new(2)).unwrap().data.is_readonly = true;
    let rows = visible_rows(&doc, &Default::default(), &TreeIconConfig::default());
    let b = rows.iter().find(|row| row.id == NodeId::new(2)).unwrap();
    assert!(b.is_bookmarked);
    assert!(b.is_readonly);
    assert_eq!(b.aux_icon, Some("ct_lockpin"));
}

#[test]
fn selection_plain_ctrl_shift_and_roots() {
    let doc = sample_doc();
    let order: Vec<NodeId> = [1, 2, 3, 4].into_iter().map(NodeId::new).collect();
    let mut sel = ct_ui::tree::SelectionModel::new();

    sel.click(NodeId::new(1), false, false, &order);
    assert_eq!(sel.selected_nodes(&order), vec![NodeId::new(1)]);

    sel.click(NodeId::new(3), true, false, &order);
    assert_eq!(
        sel.selected_nodes(&order),
        vec![NodeId::new(1), NodeId::new(3)]
    );

    sel.click(NodeId::new(2), false, false, &order);
    sel.click(NodeId::new(4), false, true, &order);
    assert_eq!(
        sel.selected_nodes(&order),
        vec![2, 3, 4]
            .into_iter()
            .map(NodeId::new)
            .collect::<Vec<_>>()
    );

    let mut roots_sel = ct_ui::tree::SelectionModel::new();
    roots_sel.click(NodeId::new(1), false, false, &order);
    roots_sel.click(NodeId::new(3), true, false, &order);
    assert_eq!(roots_sel.roots(&doc), vec![NodeId::new(1)]);
}

#[test]
fn dnd_resolves_before_after_and_into() {
    let doc = sample_doc();
    let after = DropIntent {
        target: NodeId::new(2),
        position: DropPosition::After,
    };
    let resolved = resolve_drop(&doc, &[NodeId::new(4)], &after, false).unwrap();
    assert_eq!(resolved.new_parent, NodeId::ROOT);
    assert_eq!(resolved.index, 2);

    let before = DropIntent {
        target: NodeId::new(2),
        position: DropPosition::Before,
    };
    let resolved = resolve_drop(&doc, &[NodeId::new(4)], &before, false).unwrap();
    assert_eq!(resolved.index, 1);

    let into = DropIntent {
        target: NodeId::new(2),
        position: DropPosition::Into,
    };
    let resolved = resolve_drop(&doc, &[NodeId::new(4)], &into, true).unwrap();
    assert_eq!(resolved.new_parent, NodeId::new(2));
    assert_eq!(resolved.index, 0);
    assert!(resolved.keep_focus);
}

#[test]
fn dnd_rejects_target_in_set_cycle_and_cross_parent() {
    let doc = sample_doc();

    let in_set = DropIntent {
        target: NodeId::new(1),
        position: DropPosition::After,
    };
    assert_eq!(
        resolve_drop(&doc, &[NodeId::new(1)], &in_set, false),
        Err(DndError::TargetInMoveSet)
    );

    let cycle = DropIntent {
        target: NodeId::new(3),
        position: DropPosition::Into,
    };
    assert_eq!(
        resolve_drop(&doc, &[NodeId::new(1)], &cycle, false),
        Err(DndError::Cycle)
    );

    let cross = DropIntent {
        target: NodeId::new(1),
        position: DropPosition::After,
    };
    // C(3) under A(1), B(2) under root: two moving roots under different
    // parents; target A(1) is outside the moving set.
    assert_eq!(
        resolve_drop(&doc, &[NodeId::new(3), NodeId::new(2)], &cross, false),
        Err(DndError::CrossParent)
    );
}

#[test]
fn moving_roots_crops_moving_ancestors() {
    let doc = sample_doc();
    let moving: std::collections::BTreeSet<NodeId> =
        [NodeId::new(1), NodeId::new(3), NodeId::new(4)]
            .into_iter()
            .collect();
    assert_eq!(moving_roots(&doc, &moving), vec![NodeId::new(1)]);
}

#[test]
fn stock_icons_resolve_with_fallbacks() {
    let cfg = TreeIconConfig::default();
    assert_eq!(
        primary_icon(0, ct_core::PLAIN_TEXT_SYNTAX, 0, &cfg),
        "ct_node_bullet"
    );
    assert_eq!(
        primary_icon(0, ct_core::PLAIN_TEXT_SYNTAX, 9999, &cfg),
        "ct_node_no_icon"
    );

    let cherry = TreeIconConfig {
        mode: NodeIconMode::Cherry,
        ..Default::default()
    };
    assert_eq!(
        primary_icon(0, ct_core::PLAIN_TEXT_SYNTAX, 0, &cherry),
        "cherry_red"
    );
    assert_eq!(NodeIconMode::from_token("n"), NodeIconMode::None);
    assert_eq!(NodeIconMode::from_token("c"), NodeIconMode::Cherry);
    assert_eq!(NodeIconMode::from_token("b"), NodeIconMode::Custom);

    assert_eq!(aux_icon(false, false, false, false), None);
    assert_eq!(aux_icon(true, false, false, false), Some("ct_locked"));
    assert_eq!(aux_icon(false, true, false, false), Some("ct_pin"));

    for name in [
        "ct_node_bullet",
        "ct_node_no_icon",
        "ct_locked",
        "ct_pin",
        "ct_code",
    ] {
        assert!(icon_bytes(name).is_some(), "missing embedded icon {name}");
    }
}

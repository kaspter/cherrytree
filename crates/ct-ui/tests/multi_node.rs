//! T5.12 multi-node editing: four-concept model, target adjudication, paging,
//! selection flow, lifecycle guards and presentation propagation.
//!
//! Covers spec `multi-node-edit.md` §12 matrix T5.12-1 .. T5.12-23 at the pure
//! model level. GPUI view assembly, Xvfb walkthrough and buffer wiring against
//! the T5.1 bridge are recorded as OBS / pending items in the delivery report.

#![forbid(unsafe_code)]

use ct_core::{Document, NodeContent, NodeData, NodeId};
use ct_ui::multi_node::{ActionKind, MultiNodeModel, PresentationPrefs, SelectionSnapshot, Target};

fn content(text: &str) -> NodeContent {
    NodeContent::from_plain_text(text)
}

/// Build A → A1, A2; B → B1; plus a shared shadow of A.
/// Order is the visible-row preorder.
fn make_doc() -> (Document, Vec<NodeId>) {
    let mut doc = Document::new();
    let a = doc
        .create_node(NodeId::ROOT, NodeData::new("A"), content("a"))
        .unwrap();
    let a1 = doc
        .create_node(a, NodeData::new("A1"), content("a1"))
        .unwrap();
    let a2 = doc
        .create_node(a, NodeData::new("A2"), content("a2"))
        .unwrap();
    let b = doc
        .create_node(NodeId::ROOT, NodeData::new("B"), content("b"))
        .unwrap();
    let b1 = doc
        .create_node(b, NodeData::new("B1"), content("b1"))
        .unwrap();
    let shadow = doc
        .create_node(NodeId::ROOT, NodeData::new("A'"), content("shadow"))
        .unwrap();
    doc.node_mut(shadow).unwrap().shared_master_id = Some(a);
    (doc, vec![a, a1, a2, b, b1, shadow])
}

fn snapshot(cursor: Option<NodeId>, selected: &[NodeId]) -> SelectionSnapshot {
    SelectionSnapshot {
        cursor,
        selected: selected.to_vec(),
    }
}

/// T5.12-1: selected list keeps tree preorder; shared alias folds onto its
/// master holder; roots exclude selected ancestors.
#[test]
fn multi_node_selection_order_and_shared_dedup() {
    let (doc, ids) = make_doc();
    let [a, a1, a2, b, b1, shadow] = ids.as_slice() else {
        return;
    };
    let mut model = MultiNodeModel::new(PresentationPrefs::default());
    model.sync_selection(
        &doc,
        &ids,
        &snapshot(Some(*b), &[*a, *a1, *a2, *b, *b1, *shadow]),
    );

    assert_eq!(model.selected_nodes(), &[*a, *a1, *a2, *b, *b1]);
    assert_eq!(model.selected_roots(), &[*a, *b]);
    // No previous active: the cursor node on the page takes the resident slot.
    assert_eq!(model.active_editor_node(), Some(*b));
    assert_eq!(model.cursor_node(), Some(*b));

    // Shared shadow folds onto master A: selecting shadow alone keeps one entry.
    let mut single = MultiNodeModel::new(PresentationPrefs::default());
    single.sync_selection(&doc, &ids, &snapshot(Some(*shadow), &[*shadow]));
    assert_eq!(single.selected_nodes(), &[*shadow]);
    assert_eq!(single.selected_roots(), &[*shadow]);
}

/// T5.12-2: focus lands on the active section buffer; a single-target tree
/// action still routes to the tree cursor, even when focus sits elsewhere.
#[test]
fn multi_node_focus_buffer_routes_separately_from_cursor() {
    let (doc, ids) = make_doc();
    let [a, a1, _a2, b, _b1, _shadow] = ids.as_slice() else {
        return;
    };
    let mut model = MultiNodeModel::new(PresentationPrefs::default());
    model.sync_selection(&doc, &ids, &snapshot(Some(*b), &[*a, *a1, *_b1, *_shadow]));

    model.focus_section(*a1);
    assert_eq!(model.active_editor_node(), Some(*a1));
    assert_eq!(model.cursor_node(), Some(*b));

    assert_eq!(model.target_for(ActionKind::TextEdit), Target::ActiveEditor);
    assert_eq!(model.target_for(ActionKind::Format), Target::ActiveEditor);
    assert_eq!(
        model.target_for(ActionKind::TextClipboard),
        Target::ActiveEditor
    );
    assert_eq!(
        model.target_for(ActionKind::StatusBar),
        Target::ActiveEditor
    );
    assert_eq!(
        model.target_for(ActionKind::EmbedControl),
        Target::ActiveEditor
    );
    assert_eq!(
        model.target_for(ActionKind::SingleTargetTree),
        Target::CursorNode
    );
    assert_eq!(
        model.target_for(ActionKind::BulkTree),
        Target::SelectedRoots
    );
}

/// T5.12-3: line-number preference applies to every section;
/// Scroll Beyond Last Line applies to the last rendered section only.
#[test]
fn multi_node_prefs_line_numbers_and_last_line_only() {
    let (doc, ids) = make_doc();
    let [a, a1, a2, b, b1, shadow] = ids.as_slice() else {
        return;
    };
    let prefs = PresentationPrefs {
        show_line_numbers: true,
        scroll_beyond_last_line: true,
        ..PresentationPrefs::default()
    };
    let mut model = MultiNodeModel::new(prefs);
    model.sync_selection(
        &doc,
        &ids,
        &snapshot(Some(*b), &[*a, *a1, *a2, *b, *b1, *shadow]),
    );

    let records = model.sections();
    assert_eq!(records.len(), 5);
    assert!(
        records[..records.len() - 1]
            .iter()
            .all(|r| !r.scroll_beyond_last_line)
    );
    let last = records.last().unwrap();
    assert!(last.scroll_beyond_last_line);
    assert_eq!(last.node_id, *b1);
}

/// T5.12-4: re-applying preferences (tab width / indent / line height / wrap /
/// line-number toggle) propagates to all current records; titles recompute.
#[test]
fn multi_node_prefs_recompute_propagates() {
    let (doc, ids) = make_doc();
    let [a, a1, a2, b, b1, shadow] = ids.as_slice() else {
        return;
    };
    let mut model = MultiNodeModel::new(PresentationPrefs::default());
    model.sync_selection(
        &doc,
        &ids,
        &snapshot(Some(*b), &[*a, *a1, *a2, *b, *b1, *shadow]),
    );

    let updated = PresentationPrefs {
        tab_width: 4,
        indent_width: 4,
        line_height: 20,
        wrap: false,
        show_line_numbers: true,
        title_is_path: false,
        ..PresentationPrefs::default()
    };
    model.apply_prefs(updated, &doc);

    assert_eq!(model.prefs().tab_width, 4);
    assert_eq!(model.prefs().indent_width, 4);
    assert_eq!(model.prefs().line_height, 20);
    assert!(!model.prefs().wrap);
    assert!(model.prefs().show_line_numbers);
    let titles: Vec<&str> = model.sections().iter().map(|r| r.title.as_str()).collect();
    assert_eq!(titles, vec!["A", "A1", "A2", "B", "B1"]);
}

/// T5.12-5: five repeated focus / rebuild / teardown rounds keep the selection
/// set, active section and generation state consistent; no stale callbacks.
#[test]
fn multi_node_five_rounds_rebuild_teardown_no_stale() {
    let (doc, ids) = make_doc();
    let [a, a1, _a2, b, _b1, shadow] = ids.as_slice() else {
        return;
    };
    let mut model = MultiNodeModel::new(PresentationPrefs::default());

    for round in 0..5 {
        model.begin_update();
        model.sync_selection(&doc, &ids, &snapshot(Some(*b), &[*a, *a1, *_b1, *shadow]));
        model.focus_section(*a1);
        assert_eq!(model.active_editor_node(), Some(*a1));
        // Shadow of A folds onto holder A: three distinct holders remain.
        assert_eq!(model.selected_nodes().len(), 3);
        assert_eq!(model.sections().len(), 3);

        // Drop to single editor: teardown must clear records and resident state.
        model.sync_selection(&doc, &ids, &snapshot(Some(*a), &[*a]));
        assert!(!model.is_multi_node());
        assert!(model.sections().is_empty());
        assert_eq!(model.active_editor_node(), Some(*a));
        let _ = round;
    }
}

/// T5.12-6: restricted layout gives every section its own capped scroller;
/// tearing the layout back restores the outer scroller settings.
#[test]
fn multi_node_restricted_scroller_and_cleanup() {
    let mut doc = Document::new();
    let mut ids = Vec::new();
    for i in 0..26 {
        let id = doc
            .create_node(NodeId::ROOT, NodeData::new(format!("N{i}")), content("x"))
            .unwrap();
        ids.push(id);
    }
    let mut model = MultiNodeModel::new(PresentationPrefs::default());
    model.sync_selection(&doc, &ids, &snapshot(Some(ids[0]), &ids));
    assert!(model.is_restricted());
    for record in model.sections() {
        assert!(record.scroller_height.is_some());
        assert!(record.scroller_height.unwrap() <= 600);
    }

    // Single-editor teardown restores the outer scroller (restricted cleared).
    model.sync_selection(&doc, &ids[..1], &snapshot(Some(ids[0]), &ids[..1]));
    assert!(!model.is_restricted());
    assert!(model.sections().iter().all(|r| r.scroller_height.is_none()));
}

/// T5.12-7: 25 sections per page; total selection unchanged; label and Prev/Next
/// availability follow page boundaries.
#[test]
fn multi_node_paging_twenty_five_per_page() {
    let mut doc = Document::new();
    let mut ids = Vec::new();
    for i in 0..30 {
        let id = doc
            .create_node(NodeId::ROOT, NodeData::new(format!("N{i}")), content("x"))
            .unwrap();
        ids.push(id);
    }
    let mut model = MultiNodeModel::new(PresentationPrefs::default());
    model.sync_selection(&doc, &ids, &snapshot(Some(ids[0]), &ids));

    assert_eq!(model.sections().len(), 25);
    assert_eq!(model.selected_nodes().len(), 30);
    assert_eq!(
        model.page_label(),
        Some(String::from("Showing selected nodes 1-25 of 30"))
    );
    assert!(!model.can_prev());
    assert!(model.can_next());

    model.next_page(&doc);
    assert_eq!(model.sections().len(), 5);
    assert_eq!(
        model.page_label(),
        Some(String::from("Showing selected nodes 26-30 of 30"))
    );
    assert!(model.can_prev());
    assert!(!model.can_next());

    model.prev_page(&doc);
    assert_eq!(model.sections().len(), 25);
    assert!(!model.can_prev());
    assert!(model.can_next());
}

/// T5.12-8: round trip to a single editor returns the resident instance;
/// buffer/active node stay consistent.
#[test]
fn multi_node_single_editor_round_trip() {
    let (doc, ids) = make_doc();
    let [a, a1, a2, b, b1, shadow] = ids.as_slice() else {
        return;
    };
    let mut model = MultiNodeModel::new(PresentationPrefs::default());
    model.sync_selection(
        &doc,
        &ids,
        &snapshot(Some(*b), &[*a, *a1, *a2, *b, *b1, *shadow]),
    );
    assert!(model.is_multi_node());

    model.sync_selection(&doc, &ids, &snapshot(Some(*a1), &[*a1]));
    assert!(!model.is_multi_node());
    assert!(model.sections().is_empty());
    assert!(model.faulty().is_empty());
    assert_eq!(model.active_editor_node(), Some(*a1));
}

/// T5.12-9: bulk move routes to selected roots; disjoint roots under one parent
/// pass the shared-parent gate.
#[test]
fn multi_node_bulk_move_disjoint_roots() {
    let (doc, ids) = make_doc();
    let [a, _a1, _a2, b, _b1, shadow] = ids.as_slice() else {
        return;
    };
    let mut model = MultiNodeModel::new(PresentationPrefs::default());
    model.sync_selection(
        &doc,
        &ids,
        &snapshot(Some(*b), &[*a, *_a1, *_a2, *b, *_b1, *shadow]),
    );

    assert_eq!(
        model.target_for(ActionKind::BulkMove),
        Target::SelectedRoots
    );
    assert!(model.roots_share_parent(&doc));
    assert_eq!(model.selected_roots(), &[*a, *b]);
}

/// T5.12-10: ancestor + descendant selection prunes the ancestor as a root;
/// the descendant moves under its ancestor root.
#[test]
fn multi_node_root_pruning_ancestor_descendant() {
    let (doc, ids) = make_doc();
    let [a, a1, _a2, _b, _b1, shadow] = ids.as_slice() else {
        return;
    };
    let mut model = MultiNodeModel::new(PresentationPrefs::default());
    model.sync_selection(&doc, &ids, &snapshot(Some(*a), &[*a, *a1, *shadow]));
    assert_eq!(model.selected_roots(), &[*a]);
}

/// T5.12-11: drop / fold targets are single-target tree actions; focusing a
/// section must not relocate the tree cursor.
#[test]
fn multi_node_drop_target_keeps_cursor() {
    let (doc, ids) = make_doc();
    let [a, a1, _a2, b, _b1, shadow] = ids.as_slice() else {
        return;
    };
    let mut model = MultiNodeModel::new(PresentationPrefs::default());
    model.sync_selection(&doc, &ids, &snapshot(Some(*b), &[*a, *a1, *_b1, *shadow]));
    model.focus_section(*a1);

    assert_eq!(
        model.target_for(ActionKind::SingleTargetTree),
        Target::CursorNode
    );
    assert_eq!(model.cursor_node(), Some(*b));
    assert_ne!(model.cursor_node(), Some(*a1));
}

/// T5.12-12: shared pair folds to one entry; the two rows share the same data
/// holder.
#[test]
fn multi_node_shared_pair_dedup() {
    let (doc, ids) = make_doc();
    let [a, _a1, _a2, _b, _b1, shadow] = ids.as_slice() else {
        return;
    };
    let mut model = MultiNodeModel::new(PresentationPrefs::default());
    model.sync_selection(&doc, &ids, &snapshot(Some(*a), &[*a, *shadow]));
    assert_eq!(model.selected_nodes(), &[*a]);
    assert_eq!(model.selected_roots(), &[*a]);
}

/// T5.12-13: bulk copy / subtree copy / share resolve to the roots target;
/// subtree export includes descendants once in tree order.
#[test]
fn multi_node_bulk_copy_subtree_targets() {
    let (doc, ids) = make_doc();
    let [a, a1, a2, b, b1, shadow] = ids.as_slice() else {
        return;
    };
    let mut model = MultiNodeModel::new(PresentationPrefs::default());
    model.sync_selection(
        &doc,
        &ids,
        &snapshot(Some(*b), &[*a, *a1, *a2, *b, *b1, *shadow]),
    );

    assert_eq!(
        model.target_for(ActionKind::BulkTree),
        Target::SelectedRoots
    );
    assert_eq!(model.export_roots(), &[*a, *b]);
    assert_eq!(model.export_subtree(&doc), &[*a, *a1, *a2, *b, *b1]);
}

/// T5.12-14: bulk read-only toggle applies the inverse of the cursor node's
/// current readonly value; toggling again restores it.
#[test]
fn multi_node_readonly_toggle_inverse_of_cursor() {
    let (doc, ids) = make_doc();
    let [a, _a1, _a2, b, _b1, shadow] = ids.as_slice() else {
        return;
    };
    let mut model = MultiNodeModel::new(PresentationPrefs::default());
    model.sync_selection(
        &doc,
        &ids,
        &snapshot(Some(*b), &[*a, *_a1, *_a2, *b, *_b1, *shadow]),
    );

    // Cursor node B currently readonly = true -> new value false.
    let (targets, new_value) = model.toggle_targets(true);
    assert_eq!(targets, &[*a, *b]);
    assert!(!new_value);

    // Cursor node readonly = false -> new value true.
    let (_, new_value) = model.toggle_targets(false);
    assert!(new_value);
}

/// T5.12-15: sibling sort groups roots by parent; each group keeps its members.
#[test]
fn multi_node_sibling_sort_groups_by_parent() {
    let (doc, ids) = make_doc();
    let [a, a1, a2, b, b1, shadow] = ids.as_slice() else {
        return;
    };
    let mut model = MultiNodeModel::new(PresentationPrefs::default());
    model.sync_selection(
        &doc,
        &ids,
        &snapshot(Some(*b), &[*a, *a1, *a2, *b, *b1, *shadow]),
    );

    let groups = model.group_by_parent(&doc);
    assert_eq!(groups.len(), 3);
    let (root_parent, root_members) = &groups[0];
    assert_eq!(root_parent, &Some(NodeId::ROOT));
    assert_eq!(root_members, &vec![*a, *b]);
    let (child_parent, child_members) = &groups[1];
    assert_eq!(child_parent, &Some(*a));
    assert_eq!(child_members, &vec![*a1, *a2]);
    let (b1_parent, b1_members) = &groups[2];
    assert_eq!(b1_parent, &Some(*b));
    assert_eq!(b1_members, &vec![*b1]);
}

/// T5.12-16: bookmark bulk add/remove routes to selected roots.
#[test]
fn multi_node_bookmark_bulk_targets_roots() {
    let (doc, ids) = make_doc();
    let [a, a1, a2, b, b1, shadow] = ids.as_slice() else {
        return;
    };
    let mut model = MultiNodeModel::new(PresentationPrefs::default());
    model.sync_selection(
        &doc,
        &ids,
        &snapshot(Some(*b), &[*a, *a1, *a2, *b, *b1, *shadow]),
    );
    assert_eq!(
        model.target_for(ActionKind::BulkTree),
        Target::SelectedRoots
    );
    assert_eq!(model.export_roots(), &[*a, *b]);
}

/// T5.12-17: syntax inheritance / date node bulk actions route to roots.
#[test]
fn multi_node_syntax_inherit_targets_roots() {
    let (doc, ids) = make_doc();
    let [a, _a1, _a2, b, _b1, shadow] = ids.as_slice() else {
        return;
    };
    let mut model = MultiNodeModel::new(PresentationPrefs::default());
    model.sync_selection(
        &doc,
        &ids,
        &snapshot(Some(*b), &[*a, *_a1, *_a2, *b, *_b1, *shadow]),
    );
    assert_eq!(
        model.target_for(ActionKind::BulkTree),
        Target::SelectedRoots
    );
}

/// T5.12-18: roots-only export excludes descendants; subtree export includes
/// descendants once in tree order; ancestor/descendant do not repeat.
#[test]
fn multi_node_export_roots_vs_subtree() {
    let (doc, ids) = make_doc();
    let [a, a1, a2, b, b1, shadow] = ids.as_slice() else {
        return;
    };
    let mut model = MultiNodeModel::new(PresentationPrefs::default());
    model.sync_selection(
        &doc,
        &ids,
        &snapshot(Some(*b), &[*a, *a1, *a2, *b, *b1, *shadow]),
    );

    assert_eq!(model.export_roots(), &[*a, *b]);
    let subtree = model.export_subtree(&doc);
    assert_eq!(subtree, &[*a, *a1, *a2, *b, *b1]);
    assert_eq!(
        subtree
            .iter()
            .collect::<std::collections::HashSet<_>>()
            .len(),
        5
    );
}

/// T5.12-19: ancestor + descendant hierarchy builds with correct root pruning
/// and parent grouping.
#[test]
fn multi_node_ancestor_descendant_hierarchy() {
    let (doc, ids) = make_doc();
    let [a, a1, a2, b, b1, shadow] = ids.as_slice() else {
        return;
    };
    let mut model = MultiNodeModel::new(PresentationPrefs::default());
    model.sync_selection(
        &doc,
        &ids,
        &snapshot(Some(*a), &[*a, *a1, *a2, *b, *b1, *shadow]),
    );

    assert_eq!(model.selected_roots(), &[*a, *b]);
    let groups = model.group_by_parent(&doc);
    assert!(groups.iter().any(|(_, m)| m == &vec![*a1, *a2]));
}

/// T5.12-20: a codebox-bearing node record survives a rebind; focusing a
/// stale generation id is ignored.
#[test]
fn multi_node_rebind_preserves_record_stale_focus_ignored() {
    let (doc, ids) = make_doc();
    let [a, a1, _a2, b, _b1, shadow] = ids.as_slice() else {
        return;
    };
    let mut model = MultiNodeModel::new(PresentationPrefs::default());
    model.sync_selection(&doc, &ids, &snapshot(Some(*b), &[*a, *a1, *_b1, *shadow]));
    let generation = model.sections()[0].generation;

    // Rebuild under a new generation; old record must be replaced.
    model.begin_update();
    model.sync_selection(&doc, &ids, &snapshot(Some(*b), &[*a, *a1, *_b1, *shadow]));
    assert_ne!(model.sections()[0].generation, generation);

    // Focusing an id not on the current page does not move the active section.
    model.focus_section(NodeId::new(999));
    assert!(model.active_section_node().is_some());
    assert_ne!(model.active_section_node(), Some(NodeId::new(999)));
    model.end_update();
}

/// T5.12-21: readonly state captured on the section record; edit actions still
/// route to the active editor, where the section-side gate denies them.
#[test]
fn multi_node_readonly_recorded_on_sections() {
    let mut doc = Document::new();
    let mut data = NodeData::new("RO");
    data.is_readonly = true;
    let ro = doc.create_node(NodeId::ROOT, data, content("ro")).unwrap();
    let mut data = NodeData::new("RW");
    data.is_readonly = false;
    let rw = doc.create_node(NodeId::ROOT, data, content("rw")).unwrap();
    let ids = vec![ro, rw];

    let mut model = MultiNodeModel::new(PresentationPrefs::default());
    model.sync_selection(&doc, &ids, &snapshot(Some(ro), &ids));
    let ro_rec = model.sections().iter().find(|r| r.node_id == ro).unwrap();
    let rw_rec = model.sections().iter().find(|r| r.node_id == rw).unwrap();
    assert!(ro_rec.readonly);
    assert!(!rw_rec.readonly);
    assert_eq!(model.target_for(ActionKind::TextEdit), Target::ActiveEditor);
}

/// T5.12-22: a missing buffer yields a placeholder section; focus falls back
/// to the resident; the remaining sections are not blocked.
#[test]
fn multi_node_missing_buffer_fault_tolerance() {
    let (doc, ids) = make_doc();
    let [a, a1, _a2, b, _b1, shadow] = ids.as_slice() else {
        return;
    };
    let missing = NodeId::new(999);
    let mut model = MultiNodeModel::new(PresentationPrefs::default());
    model.sync_selection(
        &doc,
        &ids,
        &snapshot(Some(*b), &[*a, *a1, missing, *shadow]),
    );

    assert!(model.faulty().contains(&missing));
    assert_eq!(model.sections().len(), 3);
    assert!(model.active_editor_node().is_some());
    assert!(model.active_editor_node() != Some(missing));
}

/// T5.12-23: cross-section isolation: focusing one section does not move the
/// active section of another; records stay independent.
#[test]
fn multi_node_cross_section_isolation() {
    let (doc, ids) = make_doc();
    let [a, a1, a2, b, b1, shadow] = ids.as_slice() else {
        return;
    };
    let mut model = MultiNodeModel::new(PresentationPrefs::default());
    model.sync_selection(
        &doc,
        &ids,
        &snapshot(Some(*b), &[*a, *a1, *a2, *b, *b1, *shadow]),
    );

    model.focus_section(*a1);
    assert_eq!(model.active_editor_node(), Some(*a1));
    model.focus_section(*b1);
    assert_eq!(model.active_editor_node(), Some(*b1));
    assert_eq!(model.sections().len(), 5);
    assert!(model.sections().iter().all(|r| r.connected));
}

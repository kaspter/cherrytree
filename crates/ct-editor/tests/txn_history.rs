//! T5.2 integration matrix: editor transactions / undo-redo controller.
//!
//! Covers spec `editor-transactions.md` §9 cases T5.2-1 .. T5.2-14. Documents are
//! synthesized through the T5.1 core ↔ rich bridge; the controller holds inverse
//! metadata only, and playback applies inverse transactions to the rich document.

#![forbid(unsafe_code)]

use ct_core::{NodeContent, NodeId};
use ct_editor::{TxnController, core_to_rich, rich_to_core};
use gpui_rich::model::block::{BlockId, Document};
use gpui_rich::model::style::InlineStyle;
use gpui_rich::model::transaction::{HistoryMergeGroup, Step, Transaction};

fn sample_doc(text: &str) -> Document {
    core_to_rich(&NodeContent::from_plain_text(text))
}

fn plain(doc: &Document) -> String {
    rich_to_core(doc).plain_text()
}

fn first_block(doc: &Document) -> BlockId {
    doc.blocks()[0].id()
}

fn insert_tx(block: BlockId, offset: usize, text: &str) -> Transaction {
    Transaction::new(vec![Step::InsertText {
        block_id: block,
        offset,
        text: text.to_owned(),
        style: None,
    }])
}

fn style_tx(block: BlockId, range: std::ops::Range<usize>) -> Transaction {
    Transaction::new(vec![Step::ApplyInlineStyle {
        block_id: block,
        range,
        style: InlineStyle::default(),
    }])
}

/// Apply an insertion at the current end and record it under the given group.
fn type_text(doc: &mut Document, ctl: &mut TxnController, text: &str, group: HistoryMergeGroup) {
    let block = first_block(doc);
    let offset = plain(doc).len();
    let applied = doc.apply(insert_tx(block, offset, text));
    ctl.record_applied(&applied, group);
}

fn atomic_group() -> HistoryMergeGroup {
    HistoryMergeGroup::Atomic
}

/// T5.2-1: consecutive typing inside one block coalesces into a single undo step.
#[test]
fn txn_t52_1_typing_burst_coalesces() {
    let mut doc = sample_doc("");
    let mut ctl = TxnController::with_defaults();
    ctl.on_node_switched(NodeId::new(1));

    let block = first_block(&doc);
    for ch in ['a', 'b', 'c'] {
        let offset = plain(&doc).len();
        let applied = doc.apply(insert_tx(block, offset, &ch.to_string()));
        ctl.record_applied(&applied, HistoryMergeGroup::Typing { block_id: block });
    }

    assert_eq!(plain(&doc), "abc");
    assert_eq!(ctl.undo_len(), 1);
    ctl.undo(&mut doc);
    assert_eq!(plain(&doc), "");
}

/// T5.2-2: a punctuation boundary splits the typing burst into two steps.
///
/// Upstream classifies alnum vs punctuation via its indicator state machine;
/// gpui-rich has no character classifier (OBS-1), so the cut is performed by the
/// caller breaking coalescing at the punctuation boundary. This case pins that
/// controller-side cut path.
#[test]
fn txn_t52_2_punctuation_boundary_separates_steps() {
    let mut doc = sample_doc("");
    let mut ctl = TxnController::with_defaults();
    ctl.on_node_switched(NodeId::new(1));

    let block = first_block(&doc);
    type_text(
        &mut doc,
        &mut ctl,
        "ab",
        HistoryMergeGroup::Typing { block_id: block },
    );
    ctl.break_coalescing();
    type_text(
        &mut doc,
        &mut ctl,
        ",cd",
        HistoryMergeGroup::Typing { block_id: block },
    );

    assert_eq!(plain(&doc), "ab,cd");
    assert_eq!(ctl.undo_len(), 2);
}

/// T5.2-3: a newline boundary separates the typing before and after the break.
#[test]
fn txn_t52_3_newline_boundary_separates_steps() {
    let mut doc = sample_doc("");
    let mut ctl = TxnController::with_defaults();
    ctl.on_node_switched(NodeId::new(1));

    let block = first_block(&doc);
    type_text(
        &mut doc,
        &mut ctl,
        "ab",
        HistoryMergeGroup::Typing { block_id: block },
    );
    ctl.break_coalescing();
    type_text(
        &mut doc,
        &mut ctl,
        "\ncd",
        HistoryMergeGroup::Typing { block_id: block },
    );

    assert_eq!(plain(&doc), "ab\ncd");
    assert_eq!(ctl.undo_len(), 2);
}

/// T5.2-4: an explicit format action is atomic; undo first reverts the later
/// typing, then the format action, then the earlier typing.
#[test]
fn txn_t52_4_format_action_is_atomic() {
    let mut doc = sample_doc("ab");
    let mut ctl = TxnController::with_defaults();
    ctl.on_node_switched(NodeId::new(1));
    let block = first_block(&doc);

    type_text(
        &mut doc,
        &mut ctl,
        "c",
        HistoryMergeGroup::Typing { block_id: block },
    );

    ctl.break_coalescing();
    let applied = doc.apply(style_tx(block, 0..2));
    ctl.record_applied(&applied, atomic_group());

    type_text(
        &mut doc,
        &mut ctl,
        "d",
        HistoryMergeGroup::Typing { block_id: block },
    );

    assert_eq!(plain(&doc), "abcd");
    assert_eq!(ctl.undo_len(), 3);

    ctl.undo(&mut doc);
    ctl.undo(&mut doc);
    ctl.undo(&mut doc);
    assert_eq!(plain(&doc), "ab");
}

/// T5.2-5: two consecutive explicit format actions each keep their own undo step.
#[test]
fn txn_t52_5_consecutive_format_actions_each_own_step() {
    let mut doc = sample_doc("ab");
    let mut ctl = TxnController::with_defaults();
    ctl.on_node_switched(NodeId::new(1));
    let block = first_block(&doc);

    for _ in 0..2 {
        let applied = doc.apply(style_tx(block, 0..1));
        ctl.record_applied(&applied, atomic_group());
    }

    assert_eq!(ctl.undo_len(), 2);
    ctl.undo(&mut doc);
    assert_eq!(ctl.undo_len(), 1);
    ctl.undo(&mut doc);
    assert_eq!(ctl.undo_len(), 0);
}

/// T5.2-6: a programmatic batch does not enter the undo stack; the document ends
/// dirty according to the reported result.
#[test]
fn txn_t52_6_programmatic_slot_records_nothing() {
    let mut doc = sample_doc("");
    let mut ctl = TxnController::with_defaults();
    ctl.on_node_switched(NodeId::new(1));
    ctl.mark_saved();

    ctl.begin_programmatic();
    let block = first_block(&doc);
    let offset = plain(&doc).len();
    let _ = doc.apply(insert_tx(block, offset, "bulk"));
    ctl.end_programmatic(true);

    assert_eq!(ctl.undo_len(), 0);
    assert!(ctl.is_dirty());
}

/// T5.2-7: undo then replay restores content step by step; the redo path is correct.
#[test]
fn txn_t52_7_undo_redo_replay_restores_content() {
    let mut doc = sample_doc("");
    let mut ctl = TxnController::with_defaults();
    ctl.on_node_switched(NodeId::new(1));

    for ch in ['a', 'b', 'c'] {
        type_text(&mut doc, &mut ctl, &ch.to_string(), atomic_group());
    }
    assert_eq!(plain(&doc), "abc");

    ctl.undo(&mut doc);
    ctl.undo(&mut doc);
    assert_eq!(plain(&doc), "a");
    assert!(ctl.can_redo());

    ctl.redo(&mut doc);
    ctl.redo(&mut doc);
    assert_eq!(plain(&doc), "abc");
}

/// T5.2-8: pushing a new action from a middle state drops the redo tail.
#[test]
fn txn_t52_8_new_action_trims_redo_tail() {
    let mut doc = sample_doc("");
    let mut ctl = TxnController::with_defaults();
    ctl.on_node_switched(NodeId::new(1));

    for ch in ['a', 'b', 'c'] {
        type_text(&mut doc, &mut ctl, &ch.to_string(), atomic_group());
    }

    ctl.undo(&mut doc);
    assert!(ctl.can_redo());
    assert_eq!(ctl.redo_len(), 1);

    type_text(&mut doc, &mut ctl, "x", atomic_group());
    assert!(!ctl.can_redo());
    assert_eq!(ctl.redo_len(), 0);
    assert_eq!(plain(&doc), "abx");
}

/// T5.2-9: histories are per-node; switching away and back keeps each stack intact.
#[test]
fn txn_t52_9_node_histories_are_isolated() {
    let mut doc = sample_doc("");
    let mut ctl = TxnController::with_defaults();

    ctl.on_node_switched(NodeId::new(1));
    type_text(&mut doc, &mut ctl, "aa", atomic_group());
    type_text(&mut doc, &mut ctl, "bb", atomic_group());

    ctl.on_node_switched(NodeId::new(2));
    type_text(&mut doc, &mut ctl, "zz", atomic_group());

    assert_eq!(ctl.undo_len_for(NodeId::new(1)), 2);
    assert_eq!(ctl.undo_len_for(NodeId::new(2)), 1);

    ctl.on_node_switched(NodeId::new(1));
    assert_eq!(ctl.undo_len(), 2);
    ctl.on_node_switched(NodeId::new(2));
    assert_eq!(ctl.undo_len(), 1);
}

/// T5.2-10: removing a node releases its history; other nodes are unaffected.
#[test]
fn txn_t52_10_node_removed_releases_history() {
    let mut doc = sample_doc("");
    let mut ctl = TxnController::with_defaults();

    ctl.on_node_switched(NodeId::new(1));
    type_text(&mut doc, &mut ctl, "aa", atomic_group());

    ctl.on_node_switched(NodeId::new(2));
    type_text(&mut doc, &mut ctl, "zz", atomic_group());

    ctl.on_node_removed(NodeId::new(1));
    assert_eq!(ctl.undo_len_for(NodeId::new(1)), 0);
    assert_eq!(ctl.undo_len_for(NodeId::new(2)), 1);
}

/// T5.2-11: an equivalent empty transaction does not enter the stack.
#[test]
fn txn_t52_11_empty_change_is_deduplicated() {
    let mut doc = sample_doc("ab");
    let mut ctl = TxnController::with_defaults();
    ctl.on_node_switched(NodeId::new(1));

    let applied = doc.apply(Transaction::new(Vec::new()));
    assert!(!ctl.record_applied(&applied, atomic_group()));
    assert!(!ctl.record_inverse(Transaction::new(Vec::new()), atomic_group()));
    assert_eq!(ctl.undo_len(), 0);
}

/// T5.2-12: savepoint marks clean after load/save; any recorded action sets dirty.
#[test]
fn txn_t52_12_savepoint_tracks_dirty_state() {
    let mut doc = sample_doc("");
    let mut ctl = TxnController::with_defaults();
    ctl.on_node_switched(NodeId::new(1));

    ctl.mark_saved();
    assert!(!ctl.is_dirty());

    type_text(&mut doc, &mut ctl, "x", atomic_group());
    assert!(ctl.is_dirty());

    ctl.mark_saved();
    assert!(!ctl.is_dirty());

    type_text(&mut doc, &mut ctl, "y", atomic_group());
    assert!(ctl.is_dirty());
}

/// T5.2-13: exceeding the capacity trims the oldest head entries; current state intact.
#[test]
fn txn_t52_13_capacity_trims_oldest_entries() {
    let mut doc = sample_doc("");
    let mut ctl = TxnController::new(3);
    ctl.on_node_switched(NodeId::new(1));

    for ch in ['a', 'b', 'c', 'd', 'e'] {
        type_text(&mut doc, &mut ctl, &ch.to_string(), atomic_group());
    }

    assert_eq!(ctl.capacity(), 3);
    assert_eq!(ctl.undo_len(), 3);
    assert_eq!(plain(&doc), "abcde");
}

/// T5.2-14: a non-recordable (non-rich-text) node never enters this History.
#[test]
fn txn_t52_14_non_recordable_node_skips_history() {
    let mut doc = sample_doc("");
    let mut ctl = TxnController::with_defaults();
    ctl.on_node_switched(NodeId::new(1));
    ctl.set_node_recordable(NodeId::new(1), false);

    let block = first_block(&doc);
    let applied = doc.apply(insert_tx(block, 0, "x"));
    ctl.record_applied(&applied, atomic_group());

    assert_eq!(ctl.undo_len(), 0);
    assert!(!ctl.can_undo());
}

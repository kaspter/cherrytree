//! T5.12 section binding / read-only policy / per-node history cache.
//!
//! Covers spec `multi-node-edit.md` §4, §6, §7 cases that the editor layer owns:
//! bind/unbind, focus switching, isolated undo/redo stacks, history release on
//! node removal, and the shared-parent bulk-move gate.

#![forbid(unsafe_code)]

use ct_core::{Document, NodeContent, NodeData, NodeId};
use ct_editor::{EditKind, SectionViewCache, ViewHandle};
use gpui_rich::model::transaction::{HistoryMergeGroup, Step, Transaction};

fn node(id: i64) -> NodeId {
    NodeId::new(id)
}

fn content(text: &str) -> NodeContent {
    NodeContent::from_plain_text(text)
}

fn plain_tx() -> Transaction {
    Transaction::new(vec![Step::InsertText {
        block_id: gpui_rich::model::block::BlockId(1),
        offset: 0,
        text: "x".to_owned(),
        style: None,
    }])
}

/// T5.12-21: readonly section rejects edit/format/delete/paste/structural;
/// read-write section accepts them.
#[test]
fn section_readonly_gates_section_commands() {
    let mut cache = SectionViewCache::new();
    cache
        .bind(node(1), Some(ViewHandle(1)), true, true, 0)
        .unwrap();
    cache
        .bind(node(2), Some(ViewHandle(2)), false, true, 0)
        .unwrap();

    for kind in [
        EditKind::Edit,
        EditKind::Format,
        EditKind::Delete,
        EditKind::Paste,
        EditKind::Structural,
    ] {
        assert!(!cache.allows(node(1), kind), "readonly rejects {kind:?}");
        assert!(cache.allows(node(2), kind), "read-write allows {kind:?}");
    }
    assert!(cache.is_readonly(node(1)));
    assert!(!cache.is_readonly(node(2)));
}

/// T5.12-23: per-node undo/redo stacks are isolated; switching away retains
/// history, switching back restores it; removing a node frees only its stack.
#[test]
fn section_history_stacks_are_isolated_and_released() {
    let mut cache = SectionViewCache::new();
    cache
        .bind(node(1), Some(ViewHandle(1)), false, true, 0)
        .unwrap();
    cache
        .bind(node(2), Some(ViewHandle(2)), false, true, 0)
        .unwrap();

    cache.focus(node(1)).unwrap();
    cache
        .txn_mut()
        .record_inverse(plain_tx(), HistoryMergeGroup::Atomic);
    cache.focus(node(2)).unwrap();
    cache
        .txn_mut()
        .record_inverse(plain_tx(), HistoryMergeGroup::Atomic);

    assert_eq!(cache.undo_len_for(node(1)), 1);
    assert_eq!(cache.undo_len_for(node(2)), 1);

    // Switch back to node 1: its retained entry must still be there.
    cache.focus(node(1)).unwrap();
    assert_eq!(cache.undo_len_for(node(1)), 1);
    assert_eq!(cache.undo_len_for(node(2)), 1);

    // Removing node 1 releases only its own history; node 2 stays intact.
    cache.remove(node(1));
    assert_eq!(cache.undo_len_for(node(1)), 0);
    assert_eq!(cache.undo_len_for(node(2)), 1);
    assert!(cache.binding(node(1)).is_none());
    assert!(cache.binding(node(2)).is_some());
}

/// T5.12-8 / lifecycle: unbind detaches the record without releasing history;
/// binding an already-bound record errors.
#[test]
fn section_bind_unbind_lifecycle() {
    let mut cache = SectionViewCache::new();
    cache
        .bind(node(1), Some(ViewHandle(7)), false, true, 3)
        .unwrap();
    assert!(cache.binding(node(1)).is_some());
    assert!(cache.bind(node(1), None, false, true, 3).is_err());

    cache.focus(node(1)).unwrap();
    assert_eq!(cache.active_node(), Some(node(1)));

    cache.unbind(node(1));
    assert!(cache.binding(node(1)).unwrap().view_handle.is_none());
    assert!(!cache.binding(node(1)).unwrap().connected);
}

/// T5.12-9 / 10: bulk move requires all roots to share one parent.
#[test]
fn section_roots_share_parent_gate() {
    let mut doc = Document::new();
    let a = doc
        .create_node(NodeId::ROOT, NodeData::new("A"), content("a"))
        .unwrap();
    let b = doc
        .create_node(a, NodeData::new("B"), content("b"))
        .unwrap();
    let c = doc
        .create_node(b, NodeData::new("C"), content("c"))
        .unwrap();

    assert!(SectionViewCache::roots_share_parent(&[a], &doc));
    // A (parent ROOT) and C (parent B) do not share a parent.
    assert!(!SectionViewCache::roots_share_parent(&[a, c], &doc));
    assert!(SectionViewCache::roots_share_parent(&[b], &doc));
    assert!(SectionViewCache::roots_share_parent(&[], &doc));
}

/// T5.12-22: an unbound node reports not-readonly and denies section commands,
/// never panics.
#[test]
fn section_unbound_node_does_not_panic() {
    let cache = SectionViewCache::new();
    assert!(!cache.is_readonly(node(99)));
    assert!(!cache.allows(node(99), EditKind::Edit));
    assert!(cache.binding(node(99)).is_none());
    assert_eq!(cache.undo_len_for(node(99)), 0);
}

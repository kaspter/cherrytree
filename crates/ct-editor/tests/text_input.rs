//! Integration tests for the T5.3 text-input / selection / IME service.
//!
//! Covers spec matrix T5.3-1 .. T5.3-6 at the service/core level: selection
//! construction, bounds placeholder, UTF-16/scalar/byte round trip, read-only
//! gate, selection replacement and preedit isolation. The GPUI view, live
//! XIM backend and transaction playback belong to the pane adapter / T5.2.

#![forbid(unsafe_code)]

use ct_core::{Block, NodeContent, TextSpan};
use ct_editor::ime::{HeadlessIme, TextInputHost};
use ct_editor::selection::{Affinity, DocPos, TextSelection};
use ct_editor::text_input::{EditGroup, EditPolicy, InputRange, TextInputService};
use ct_editor::{byte_to_scalar, scalar_to_byte, scalar_to_utf16, utf16_len, utf16_to_scalar};

fn plain(text: &str) -> NodeContent {
    NodeContent::from_plain_text(text)
}

fn two_blocks(first: &str, second: &str) -> NodeContent {
    NodeContent::from_parts(
        vec![
            Block::new(None, vec![TextSpan::plain(first)]),
            Block::new(None, vec![TextSpan::plain(second)]),
        ],
        Vec::new(),
    )
}

/// T5.3-1: caret / collapsed / range / cross-block mixed selection.
#[test]
fn t53_1_selection_construction() {
    let caret = TextSelection::caret(DocPos::new(0, 3), Affinity::Downstream);
    assert!(caret.is_collapsed());
    assert!(!caret.is_cross_block());
    assert_eq!(caret.anchor, caret.focus);

    let anchor = DocPos::new(1, 2);
    let focus = DocPos::new(0, 4);
    let range = TextSelection::range(anchor, focus, Affinity::Upstream);
    assert!(!range.is_collapsed());
    assert!(range.is_cross_block());
    assert_eq!(range.min_pos(), focus);
    assert_eq!(range.max_pos(), anchor);
    assert!(range.contains(DocPos::new(0, 4)));
    assert!(range.contains(DocPos::new(1, 2)));
    assert!(!range.contains(DocPos::new(0, 0)));
}

/// T5.3-2: range bounds query; headless adapter returns None, empty range does
/// not panic.
#[test]
fn t53_2_bounds_placeholder() {
    let ime = HeadlessIme::new();
    assert_eq!(ime.selection(), None);
    let empty = InputRange::new(0, 0);
    let non_empty = InputRange::new(2, 5);
    assert!(ime.bounds_for_range(&empty).is_none());
    assert!(ime.bounds_for_range(&non_empty).is_none());
}

/// T5.3-3: UTF-16 ↔ scalar ↔ byte round trip, incl. non-BMP characters.
#[test]
fn t53_3_offset_conversion_round_trip() {
    let ascii = "hello";
    for s in 0..=ascii.chars().count() {
        let u = scalar_to_utf16(ascii, s);
        assert_eq!(utf16_to_scalar(ascii, u), s);
        let b = scalar_to_byte(ascii, s);
        assert_eq!(byte_to_scalar(ascii, b), s);
    }

    // Emoji + supplementary ideograph: two UTF-16 units each.
    let mixed = "a😀𠀀b";
    assert_eq!(mixed.chars().count(), 4);
    assert_eq!(utf16_len(mixed), 6);
    for s in 0..=mixed.chars().count() {
        let u = scalar_to_utf16(mixed, s);
        assert_eq!(utf16_to_scalar(mixed, u), s);
        let b = scalar_to_byte(mixed, s);
        assert_eq!(byte_to_scalar(mixed, b), s);
    }
    // Surrogate halves of the emoji (scalar 1) both snap to scalar 1.
    assert_eq!(scalar_to_utf16(mixed, 1), 1);
    assert_eq!(utf16_to_scalar(mixed, 1), 1);
    assert_eq!(utf16_to_scalar(mixed, 2), 1);
}

/// T5.3-4: read-only policy refuses write paths but keeps selection; static
/// preview closes selection too.
#[test]
fn t53_4_read_only_gate() {
    let mut viewer = TextInputService::new(EditPolicy::Viewer);
    assert!(!viewer.accepts_input());
    assert!(viewer.allows_selection());

    let mut content = plain("hello");
    assert!(
        viewer
            .replace_text_in_range(&mut content, InputRange::new(5, 5), "x", EditGroup::Typing)
            .is_err()
    );
    assert!(
        viewer
            .paste_plain(&mut content, InputRange::new(0, 0), "x")
            .is_err()
    );
    assert!(viewer.delete_at(&mut content, 0, true).is_err());
    assert_eq!(content.plain_text(), "hello");

    let preview = TextInputService::new(EditPolicy::StaticPreview);
    assert!(!preview.accepts_input());
    assert!(!preview.allows_selection());

    let mut editable = TextInputService::new(EditPolicy::Editable);
    assert!(editable.accepts_input());
    assert!(editable.allows_selection());
    let _ = editable
        .replace_text_in_range(&mut content, InputRange::new(5, 5), "!", EditGroup::Typing)
        .unwrap();
    assert_eq!(content.plain_text(), "hello!");
}

/// T5.3-5: non-empty selection replacement overwrites the old selection and
/// reports an Atomic-ish explicit action.
#[test]
fn t53_5_selection_replacement() {
    let mut svc = TextInputService::new(EditPolicy::Editable);
    let mut content = plain("hello world");
    let outcome = svc
        .replace_text_in_range(&mut content, InputRange::new(0, 5), "hi", EditGroup::Atomic)
        .unwrap();
    assert!(outcome.changed);
    assert_eq!(outcome.inserted, "hi");
    assert_eq!(outcome.erased, InputRange::new(0, 5));
    assert_eq!(content.plain_text(), "hi world");

    // Paste rides the same replacement path as one Atomic step.
    let pasted = svc
        .paste_plain(&mut content, InputRange::new(3, 8), "there")
        .unwrap();
    assert!(pasted.changed);
    assert_eq!(pasted.group, EditGroup::Atomic);
    assert_eq!(content.plain_text(), "hi there");
}

/// T5.3-6: preedit is isolated from the document and History; cancel discards,
/// commit applies exactly once.
#[test]
fn t53_6_preedit_isolation() {
    let mut svc = TextInputService::new(EditPolicy::Editable);
    let mut content = plain("ab");

    let marked = svc
        .replace_and_mark_text_in_range(&content, InputRange::new(2, 2), "ni", None)
        .unwrap();
    assert_eq!(marked, InputRange::new(2, 2));
    // Preedit does not mutate the document.
    assert_eq!(content.plain_text(), "ab");
    assert_eq!(svc.marked_text_range(), Some(InputRange::new(2, 2)));

    // Cancel: uncommitted text dropped, document untouched.
    svc.cancel_preedit();
    assert_eq!(svc.marked_text_range(), None);
    assert_eq!(content.plain_text(), "ab");

    // A fresh preedit commits as one Atomic step.
    let _ = svc
        .replace_and_mark_text_in_range(&content, InputRange::new(2, 2), "ni", None)
        .unwrap();
    let committed = svc.commit_preedit(&mut content).unwrap();
    assert!(committed.changed);
    assert_eq!(committed.group, EditGroup::Atomic);
    assert_eq!(content.plain_text(), "abni");
    // Second commit without a new preedit reports no change.
    let again = svc.commit_preedit(&mut content).unwrap();
    assert!(!again.changed);
    assert_eq!(content.plain_text(), "abni");
}

/// Deletion paths: backspace/delete around a caret, cross-block merge.
#[test]
fn delete_around_caret_and_merge() {
    let mut svc = TextInputService::new(EditPolicy::Editable);
    let mut content = plain("abc");
    let out = svc.delete_at(&mut content, 1, true).unwrap();
    assert!(out.changed);
    assert_eq!(content.plain_text(), "bc");

    let mut merged = two_blocks("abc", "def");
    let out = svc.delete_at(&mut merged, 3, true).unwrap();
    assert!(out.changed);
    assert_eq!(merged.blocks.len(), 1);
    assert_eq!(merged.plain_text(), "abcdef");
}

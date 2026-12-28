//! Integration tests for the T5.5 paragraph break / continuation service.
//!
//! Covers spec matrix L-14 (empty-item exit, non-empty continuation) and
//! L-15 (Shift+Enter soft break), plus the read-only gate and out-of-range
//! rejection for the paragraph service.

#![forbid(unsafe_code)]

use ct_core::{Block, NodeContent, SpanStyle, TextSpan};
use ct_editor::{ListEditError, ParagraphEditService};

fn content_from(text: &str) -> NodeContent {
    let blocks: Vec<Block> = text
        .lines()
        .map(|line| Block::new(None, vec![TextSpan::new(line, SpanStyle::default())]))
        .collect();
    NodeContent {
        blocks,
        anchors: Vec::new(),
    }
}

fn plain_text(content: &NodeContent) -> String {
    content
        .blocks
        .iter()
        .map(|block| {
            block
                .spans
                .iter()
                .map(|span| span.text.as_str())
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

// L-14: empty level-0 numbered item exits the list; following siblings are
// renumbered.
#[test]
fn l14_empty_level_zero_number_exits_and_renumbers() {
    let mut content = content_from("1) \n2) second");
    let para = ParagraphEditService::new(false);

    let result = para.on_enter(&mut content, 0).expect("enter");
    assert_eq!(result, None);
    // The exited paragraph is kept as an empty plain line (spec §6.1).
    assert_eq!(plain_text(&content), "\n1) second");
}

// L-14: empty nested numbered item demotes one level and exits; the following
// nested sibling is renumbered at the original level.
#[test]
fn l14_empty_nested_number_exits() {
    let mut content = content_from("   1- \n   2- nested");
    let para = ParagraphEditService::new(false);

    let result = para.on_enter(&mut content, 0).expect("enter");
    assert_eq!(result, None);
    assert_eq!(plain_text(&content), "\n   1- nested");
}

// L-14: empty level-0 bullet exits to a kept plain empty paragraph.
#[test]
fn l14_empty_bullet_exits_to_plain_line() {
    let mut content = content_from("- ");
    let para = ParagraphEditService::new(false);

    let result = para.on_enter(&mut content, 0).expect("enter");
    assert_eq!(result, None);
    assert_eq!(plain_text(&content), "");
}

// L-14: non-empty bullet continues with a fresh level-0 bullet.
#[test]
fn l14_non_empty_bullet_continues() {
    let mut content = content_from("- item");
    let para = ParagraphEditService::new(false);

    let inserted = para
        .on_enter(&mut content, 0)
        .expect("enter")
        .expect("new line");
    assert_eq!(inserted, 1);
    assert_eq!(plain_text(&content), "- item\n- ");
}

// L-14: non-list paragraph returns None (auto-indent inheritance deferred).
#[test]
fn l14_plain_paragraph_returns_none() {
    let mut content = content_from("plain paragraph");
    let para = ParagraphEditService::new(false);
    assert!(para.on_enter(&mut content, 0).expect("enter").is_none());
    assert_eq!(plain_text(&content), "plain paragraph");
}

// L-15: Shift+Enter inserts a level-matched continuation line with no marker.
#[test]
fn l15_soft_break_inserts_continuation_indent() {
    let mut level_zero = content_from("• item");
    let para = ParagraphEditService::new(false);
    let inserted = para
        .on_soft_break(&mut level_zero, 0)
        .expect("soft break")
        .expect("new line");
    assert_eq!(inserted, 1);
    assert_eq!(plain_text(&level_zero), "• item\n   ");

    let mut level_one = content_from("   → item");
    let inserted = para
        .on_soft_break(&mut level_one, 0)
        .expect("soft break")
        .expect("new line");
    assert_eq!(inserted, 1);
    assert_eq!(plain_text(&level_one), "   → item\n      ");
}

#[test]
fn l15_readonly_refuses_enter_and_soft_break() {
    let initial = "1) Apple\n- bullet";
    let mut content = content_from(initial);
    let para = ParagraphEditService::new(true);

    assert!(matches!(
        para.on_enter(&mut content, 0),
        Err(ListEditError::ReadOnly)
    ));
    assert!(matches!(
        para.on_soft_break(&mut content, 0),
        Err(ListEditError::ReadOnly)
    ));
    assert_eq!(plain_text(&content), initial);
}

#[test]
fn out_of_range_is_reported() {
    let mut content = content_from("only one");
    let para = ParagraphEditService::new(false);
    assert!(matches!(
        para.on_enter(&mut content, 9),
        Err(ListEditError::OutOfRange)
    ));
    assert!(matches!(
        para.on_soft_break(&mut content, 9),
        Err(ListEditError::OutOfRange)
    ));
}

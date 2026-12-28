//! Integration tests for the T5.5 list edit service.
//!
//! Covers spec matrix L-01..L-13 and L-16..L-18 at the service/core level:
//! prefix parsing, list toggle and exit, kind conversion, mixed selection
//! indentation (lists + plain lines), numbered renumbering, todo rotation,
//! paragraph indentation, the read-only gate, and the bridge plain-text
//! round-trip. Enter/soft-break continuation scenarios live in
//! `paragraph_edit.rs`.

#![forbid(unsafe_code)]

use ct_core::{Block, NodeContent, SpanStyle, TextSpan};
use ct_editor::{
    IndentConfig, ListEditError, ListEditService, ListType, core_to_rich, rich_to_core,
};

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

fn service() -> ListEditService {
    ListEditService::new(false, IndentConfig::default())
}

// L-01: CtListInfo_2 — plain paragraph then two level-0 bullets.
#[test]
fn l01_parses_plain_then_two_bullets() {
    let content = content_from("ciao\n- primo elemento con tag\n- secondo elemento");
    let svc = service();

    assert_eq!(
        svc.list_info_at(&content, 0).unwrap().r#type,
        ListType::None
    );
    let first = svc.list_info_at(&content, 1).unwrap();
    assert_eq!(first.r#type, ListType::Bullet);
    assert_eq!(first.level, 0);
    assert_eq!(first.num_seq, -1);
    let second = svc.list_info_at(&content, 2).unwrap();
    assert_eq!(second.r#type, ListType::Bullet);
    assert_eq!(second.level, 0);
}

// L-02: CtListInfo_1 — nested bullet/number levels and sequence numbers.
#[test]
fn l02_parses_nested_bullet_and_number_levels() {
    let text = [
        "- primo elemento",
        "- secondo elemento",
        "   su più righe",
        "   → terzo elemento indentato",
        "   → quarto su",
        "      più 1",
        "      più 2",
        "      più 3",
        "      ⇒ ancora un livello",
        "         su più righe",
        "      ⇒ stesso livello",
        "         • ancora uno avanti",
        "",
        "1. primo elemento",
        "2. secondo elemento",
        "   su più righe",
        "   1) terzo indentato",
        "   2) quarto su",
        "      più 1",
        "      più 2",
        "      1- ancora un livello",
        "         1> ancora uno avanti",
    ]
    .join("\n");
    let content = content_from(&text);
    let svc = service();

    let assert = |line: usize, expect: ListType, level: u32, num: i32| {
        let info = svc.list_info_at(&content, line).unwrap();
        assert_eq!(info.r#type, expect, "line {line}");
        assert_eq!(info.level, level, "line {line}");
        assert_eq!(info.num_seq, num, "line {line}");
    };

    assert(0, ListType::Bullet, 0, -1);
    assert(1, ListType::Bullet, 0, -1);
    assert(3, ListType::Bullet, 1, -1);
    assert(4, ListType::Bullet, 1, -1);
    assert(8, ListType::Bullet, 2, -1);
    assert(11, ListType::Bullet, 3, -1);
    assert(12, ListType::None, 0, -1);
    assert(13, ListType::Number, 0, 1);
    assert(14, ListType::Number, 0, 2);
    assert(16, ListType::Number, 1, 1);
    assert(17, ListType::Number, 1, 2);
    assert(20, ListType::Number, 2, 1);
    assert(21, ListType::Number, 3, 1);
}

// L-03: RenumberFollowingNumberedItems — blank line splits sections; the
// following section is renumbered 3, 4, the earlier section stays 1, 2.
#[test]
fn l03_renumber_starts_after_blank_section_break() {
    let mut content = content_from("1) first\n2) second\n\n4) third\n5) fourth");
    service()
        .renumber_following(&mut content, 3, 3, 0)
        .expect("renumber");
    let expected = "1) first\n2) second\n\n3) third\n4) fourth";
    assert_eq!(plain_text(&content), expected);
}

// L-04: InsertMiddleNumberedItem — enter continuation inserts the new item
// and following siblings shift 4, 5.
#[test]
fn l04_continuation_renumbers_following_siblings() {
    let mut content = content_from("1) first\n2) second\n3) third\n   third bis\n4) fourth");
    // Drive the continuation through the paragraph service (L-14 path).
    use ct_editor::ParagraphEditService;
    let para = ParagraphEditService::new(false);
    let inserted = para
        .on_enter(&mut content, 1)
        .expect("enter")
        .expect("new line");
    assert_eq!(inserted, 2);

    let expected = "1) first\n2) second\n3) \n4) third\n   third bis\n5) fourth";
    assert_eq!(plain_text(&content), expected);
}

// L-05: SelectionIndentOnlyLists — level +1 glyph rotation, round-trip back.
#[test]
fn l05_only_lists_indent_and_round_trip() {
    let initial = "- one\n- two\n- three\n   → three lv2.1\n   → three lv2.2\n- four";
    let mut content = content_from(initial);
    let svc = service();

    assert!(
        svc.selection_indent(&mut content, 0..6, true)
            .expect("indent")
    );
    let expected_up =
        "   → one\n   → two\n   → three\n      ⇒ three lv2.1\n      ⇒ three lv2.2\n   → four";
    assert_eq!(plain_text(&content), expected_up);

    assert!(
        svc.selection_indent(&mut content, 0..6, false)
            .expect("outdent")
    );
    assert_eq!(plain_text(&content), initial);
}

// L-06: SelectionIndentMixedListAndText — lists change level, plain lines
// gain/lose a Tab; round-trip restores the original text.
#[test]
fn l06_mixed_list_and_text_tab_round_trip() {
    let initial = [
        "some text which is not part of a list",
        "- one",
        "- two first line",
        "   two second line",
        "- three",
        "   → three dot one indented one more level",
        "   → three dot two indented one more level, first",
        "      and second of three dot two",
        "other text that is not part of the list",
    ]
    .join("\n");
    let mut content = content_from(&initial);
    let svc = service();

    assert!(
        svc.selection_indent(&mut content, 0..9, true)
            .expect("indent")
    );
    let expected_up = [
        "\tsome text which is not part of a list",
        "   → one",
        "   → two first line",
        "      two second line",
        "   → three",
        "      ⇒ three dot one indented one more level",
        "      ⇒ three dot two indented one more level, first",
        "         and second of three dot two",
        "\tother text that is not part of the list",
    ]
    .join("\n");
    assert_eq!(plain_text(&content), expected_up);

    assert!(
        svc.selection_indent(&mut content, 0..9, false)
            .expect("outdent")
    );
    assert_eq!(plain_text(&content), initial);
}

// L-07: SelectionIndentMixedSpaces — spaces_instead_tabs, tabs_width 4.
#[test]
fn l07_mixed_spaces_indent_round_trip() {
    let initial = "intro text\n- item one\noutro text";
    let mut content = content_from(initial);
    let config = IndentConfig {
        spaces_instead_tabs: true,
        tabs_width: 4,
    };
    let svc = ListEditService::new(false, config);

    assert!(
        svc.selection_indent(&mut content, 0..3, true)
            .expect("indent")
    );
    let expected_up = "    intro text\n   → item one\n    outro text";
    assert_eq!(plain_text(&content), expected_up);

    assert!(
        svc.selection_indent(&mut content, 0..3, false)
            .expect("outdent")
    );
    assert_eq!(plain_text(&content), initial);
}

// L-08: SelectionIndentPartialFirstLine — a selection starting after the
// prefix still participates with the whole paragraph.
#[test]
fn l08_partial_first_line_still_indents_whole_paragraph() {
    let initial = "   → item one\n   → item two";
    let mut content = content_from(initial);
    let svc = service();

    // Range covers both lines even though the caret starts past the prefix.
    assert!(
        svc.selection_indent(&mut content, 0..2, true)
            .expect("indent")
    );
    let expected = "      ⇒ item one\n      ⇒ item two";
    assert_eq!(plain_text(&content), expected);
}

// L-09: NumberedListIndentRenumber — indent one numbered item; it resets to
// 1- at the new level, the following outer sibling keeps the outer sequence.
#[test]
fn l09_single_number_indent_renumbers_outer_tail() {
    let initial = "1) Apple\n2) Banana\n3) Cherry\n4) Date";
    let mut content = content_from(initial);
    let svc = service();

    assert!(
        svc.selection_indent(&mut content, 2..3, true)
            .expect("indent")
    );
    let expected = "1) Apple\n2) Banana\n   1- Cherry\n3) Date";
    assert_eq!(plain_text(&content), expected);

    assert!(
        svc.selection_indent(&mut content, 2..3, false)
            .expect("outdent")
    );
    assert_eq!(plain_text(&content), initial);
}

// L-10: NumberedListMultiIndentRenumber — two items indent together; new
// level numbers 1-, 2-, outer tail renumbers 3, 4.
#[test]
fn l10_multi_number_indent_renumbers_both_levels() {
    let initial = "1) Apple\n2) Banana\n3) Cherry\n4) Date\n5) Elderberry\n6) Fig";
    let mut content = content_from(initial);
    let svc = service();

    assert!(
        svc.selection_indent(&mut content, 2..4, true)
            .expect("indent")
    );
    let expected = "1) Apple\n2) Banana\n   1- Cherry\n   2- Date\n3) Elderberry\n4) Fig";
    assert_eq!(plain_text(&content), expected);

    assert!(
        svc.selection_indent(&mut content, 2..4, false)
            .expect("outdent")
    );
    assert_eq!(plain_text(&content), initial);
}

// L-11: NumberedListNestedSeparateSections — indent one nested item; the
// sibling section is untouched.
#[test]
fn l11_nested_separate_section_is_isolated() {
    let initial = "1) Section One\n   1- Apple\n   2- Banana\n2) Section Two\n   1- Cat\n   2- Dog";
    let mut content = content_from(initial);
    let svc = service();

    assert!(
        svc.selection_indent(&mut content, 1..2, true)
            .expect("indent")
    );
    let expected =
        "1) Section One\n      1> Apple\n   1- Banana\n2) Section Two\n   1- Cat\n   2- Dog";
    assert_eq!(plain_text(&content), expected);

    assert!(
        svc.selection_indent(&mut content, 1..2, false)
            .expect("outdent")
    );
    assert_eq!(plain_text(&content), initial);
}

// L-12: toggle plain → bullet → exit; body text survives both directions.
#[test]
fn l12_toggle_bullet_twice_exits_list() {
    let mut content = content_from("hello world");
    let svc = service();

    assert!(
        svc.toggle_list(&mut content, 0..1, ListType::Bullet)
            .expect("on")
    );
    assert_eq!(plain_text(&content), "• hello world");

    assert!(
        svc.toggle_list(&mut content, 0..1, ListType::Bullet)
            .expect("off")
    );
    assert_eq!(plain_text(&content), "hello world");
}

// L-13: bullet → number conversion replaces the prefix with a numbered one.
#[test]
fn l13_bullet_to_number_conversion() {
    let mut content = content_from("- hello");
    let svc = service();

    svc.toggle_list(&mut content, 0..1, ListType::Number)
        .expect("convert");
    assert_eq!(plain_text(&content), "1. hello");
}

// L-16: todo glyph cycles ☐ → ☑ → ☒ → ☐.
#[test]
fn l16_todo_rotates_three_states() {
    let mut content = content_from("☐ done");
    let svc = service();

    svc.todo_rotate(&mut content, 0).expect("rotate 1");
    assert_eq!(plain_text(&content), "☑ done");
    svc.todo_rotate(&mut content, 0).expect("rotate 2");
    assert_eq!(plain_text(&content), "☒ done");
    svc.todo_rotate(&mut content, 0).expect("rotate 3");
    assert_eq!(plain_text(&content), "☐ done");
}

#[test]
fn l16_todo_rejects_non_todo_line() {
    let mut content = content_from("• bullet");
    let err = service().todo_rotate(&mut content, 0);
    assert!(matches!(err, Err(ListEditError::InvalidList)));
}

// L-17: paragraph indentation only touches plain lines' leading whitespace.
#[test]
fn l17_paragraph_indent_plain_lines() {
    let mut content = content_from("text one\n- bullet\ntext two");
    let svc = service();

    assert!(
        svc.indent_paragraph(&mut content, 0..3, true)
            .expect("indent")
    );
    assert_eq!(plain_text(&content), "\ttext one\n- bullet\n\ttext two");
    assert!(
        svc.indent_paragraph(&mut content, 0..3, false)
            .expect("outdent")
    );
    assert_eq!(plain_text(&content), "text one\n- bullet\ntext two");
}

// L-18: read-only gate refuses every write; content is unchanged.
#[test]
fn l18_readonly_refuses_all_writes() {
    let initial = "1) Apple\n- bullet\nplain";
    let mut content = content_from(initial);
    let svc = ListEditService::new(true, IndentConfig::default());

    assert!(matches!(
        svc.toggle_list(&mut content, 0..1, ListType::Bullet),
        Err(ListEditError::ReadOnly)
    ));
    assert!(matches!(
        svc.selection_indent(&mut content, 0..3, true),
        Err(ListEditError::ReadOnly)
    ));
    assert!(matches!(
        svc.todo_rotate(&mut content, 0),
        Err(ListEditError::ReadOnly)
    ));
    assert!(matches!(
        svc.indent_paragraph(&mut content, 0..1, true),
        Err(ListEditError::ReadOnly)
    ));
    assert!(matches!(
        svc.renumber_following(&mut content, 1, 3, 0),
        Err(ListEditError::ReadOnly)
    ));
    assert_eq!(plain_text(&content), initial);
}

#[test]
fn out_of_range_is_reported() {
    let mut content = content_from("only one");
    let svc = service();
    assert!(matches!(
        svc.toggle_list(&mut content, 5..6, ListType::Bullet),
        Err(ListEditError::OutOfRange)
    ));
    assert!(matches!(
        svc.todo_rotate(&mut content, 9),
        Err(ListEditError::OutOfRange)
    ));
}

// Bridge round-trip keeps the list prefix plain text intact.
#[test]
fn bridge_round_trip_preserves_list_prefix_text() {
    let initial = "• bullet\n1. numbered\n☐ todo";
    let core = content_from(initial);
    let rich = core_to_rich(&core);
    let back = rich_to_core(&rich);
    assert_eq!(plain_text(&back), initial);
}

//! T10.5 headless assertions for the display-free rich-content command layer.
//!
//! `lib.rs` does not export `rich_ops` yet (write-domain: T10.6 adds
//! `pub mod rich_ops;`); the module is included by path below, matching the
//! established `find_bar` test shim pattern.

#![forbid(unsafe_code)]

#[path = "../src/rich_ops.rs"]
mod rich_ops;

use rich_ops::{
    CharFormatAction, CodeboxAction, ListAction, ObjectAction, ParagraphAction, ParagraphAlign,
    RichCategory, RichIntent, RichOpError, RowColDirection, TableAction, TextTransform,
    apply_text_transform, classify_command_id, describe_blocked,
};

// ---------- Text transforms: case ----------

#[test]
fn lowercase_ascii() {
    assert_eq!(
        apply_text_transform("AbC Def", TextTransform::Lowercase, 4),
        "abc def"
    );
}

#[test]
fn uppercase_ascii() {
    assert_eq!(
        apply_text_transform("AbC Def", TextTransform::Uppercase, 4),
        "ABC DEF"
    );
}

#[test]
fn lowercase_unicode() {
    assert_eq!(
        apply_text_transform("ÉCHÉANCE", TextTransform::Lowercase, 4),
        "échéance"
    );
}

#[test]
fn uppercase_unicode() {
    assert_eq!(
        apply_text_transform("café", TextTransform::Uppercase, 4),
        "CAFÉ"
    );
}

#[test]
fn toggle_case_mixed_ascii() {
    assert_eq!(
        apply_text_transform("AbC 123 xY", TextTransform::ToggleCase, 4),
        "aBc 123 Xy"
    );
}

#[test]
fn toggle_case_non_letters_unchanged() {
    assert_eq!(
        apply_text_transform("123 !@#", TextTransform::ToggleCase, 4),
        "123 !@#"
    );
}

// ---------- Text transforms: whitespace ----------

#[test]
fn trim_trailing_spaces_and_tabs_multiline() {
    let input = "foo   \nbar\t\nbaz\n";
    assert_eq!(
        apply_text_transform(input, TextTransform::TrimTrailingWhitespace, 4),
        "foo\nbar\nbaz\n"
    );
}

#[test]
fn trim_preserves_leading_and_internal() {
    let input = "  a b  c \n\tx y\t";
    assert_eq!(
        apply_text_transform(input, TextTransform::TrimTrailingWhitespace, 4),
        "  a b  c\n\tx y"
    );
}

#[test]
fn trim_whitespace_only_lines() {
    let input = "a\n   \t\nb";
    assert_eq!(
        apply_text_transform(input, TextTransform::TrimTrailingWhitespace, 4),
        "a\n\nb"
    );
}

#[test]
fn tabs_to_spaces_fixed_width() {
    assert_eq!(
        apply_text_transform("a\tb\t", TextTransform::TabsToSpaces, 4),
        "a    b    "
    );
}

#[test]
fn tabs_to_spaces_interior_kept() {
    assert_eq!(
        apply_text_transform("x\ty z", TextTransform::TabsToSpaces, 2),
        "x  y z"
    );
}

#[test]
fn spaces_to_tabs_exact_multiple() {
    assert_eq!(
        apply_text_transform("    foo", TextTransform::SpacesToTabs, 4),
        "\tfoo"
    );
}

#[test]
fn spaces_to_tabs_remainder_kept() {
    assert_eq!(
        apply_text_transform("     foo", TextTransform::SpacesToTabs, 4),
        "\t foo"
    );
}

#[test]
fn spaces_to_tabs_other_lines_preserved() {
    let input = "    foo\nbar\n   baz";
    assert_eq!(
        apply_text_transform(input, TextTransform::SpacesToTabs, 4),
        "\tfoo\nbar\n   baz"
    );
}

#[test]
fn transform_empty_string() {
    assert_eq!(apply_text_transform("", TextTransform::Lowercase, 4), "");
    assert_eq!(apply_text_transform("", TextTransform::SpacesToTabs, 0), "");
}

#[test]
fn tab_width_zero_does_not_panic() {
    // tab_width 0 按 1 处理；仅要求不 panic 且结果为合法字符串。
    let out = apply_text_transform("\t   x", TextTransform::SpacesToTabs, 0);
    assert!(out.contains('x'));
    let out = apply_text_transform("\tx", TextTransform::TabsToSpaces, 0);
    assert_eq!(out, " x");
}

// ---------- Classification: char format ----------

#[test]
fn classify_char_format_actions() {
    let cases = [
        ("fmt_bold", CharFormatAction::Bold),
        ("fmt_italic", CharFormatAction::Italic),
        ("fmt_underline", CharFormatAction::Underline),
        ("fmt_strikethrough", CharFormatAction::Strikethrough),
        ("fmt_monospace", CharFormatAction::Monospace),
        ("fmt_subscript", CharFormatAction::Subscript),
        ("fmt_superscript", CharFormatAction::Superscript),
        ("fmt_small", CharFormatAction::Small),
        ("fmt_color_fg", CharFormatAction::TextColorFg),
        ("fmt_color_bg", CharFormatAction::TextColorBg),
        ("fmt_rm", CharFormatAction::ClearFormatting),
        ("fmt_clone", CharFormatAction::CloneFormat),
        ("fmt_latest", CharFormatAction::RepeatFormat),
    ];
    for (id, expected) in cases {
        let action = classify_command_id(id, None).unwrap().expect("mapped");
        assert_eq!(action.intent, RichIntent::Char(expected), "{id}");
        assert_eq!(action.source_id, id);
        assert_eq!(action.category(), RichCategory::Char);
    }
}

#[test]
fn classify_paragraph_heading_and_align() {
    let action = classify_command_id("fmt_h3", None)
        .unwrap()
        .expect("mapped");
    assert_eq!(
        action.intent,
        RichIntent::Paragraph(ParagraphAction::Heading(Some(3)))
    );

    let action = classify_command_id("fmt_justify_center", None)
        .unwrap()
        .expect("mapped");
    assert_eq!(
        action.intent,
        RichIntent::Paragraph(ParagraphAction::Align(ParagraphAlign::Center))
    );

    let action = classify_command_id("fmt_justify_fill", None)
        .unwrap()
        .expect("mapped");
    assert_eq!(
        action.intent,
        RichIntent::Paragraph(ParagraphAction::Align(ParagraphAlign::Justify))
    );
}

#[test]
fn classify_paragraph_indent_and_rule() {
    let action = classify_command_id("fmt_indent", None)
        .unwrap()
        .expect("mapped");
    assert_eq!(
        action.intent,
        RichIntent::Paragraph(ParagraphAction::Indent)
    );
    let action = classify_command_id("fmt_unindent", None)
        .unwrap()
        .expect("mapped");
    assert_eq!(
        action.intent,
        RichIntent::Paragraph(ParagraphAction::Outdent)
    );
    let action = classify_command_id("insert_horiz_rule", None)
        .unwrap()
        .expect("mapped");
    assert_eq!(
        action.intent,
        RichIntent::Paragraph(ParagraphAction::HorizontalRule)
    );
}

#[test]
fn classify_list_actions() {
    let action = classify_command_id("handle_bull_list", None)
        .unwrap()
        .expect("mapped");
    assert_eq!(action.intent, RichIntent::List(ListAction::Bullet));
    let action = classify_command_id("handle_num_list", None)
        .unwrap()
        .expect("mapped");
    assert_eq!(action.intent, RichIntent::List(ListAction::Ordered));
    let action = classify_command_id("handle_todo_list", None)
        .unwrap()
        .expect("mapped");
    assert_eq!(action.intent, RichIntent::List(ListAction::Checklist));
}

#[test]
fn classify_table_actions() {
    let action = classify_command_id("table_row_add", None)
        .unwrap()
        .expect("mapped");
    assert_eq!(
        action.intent,
        RichIntent::Table(TableAction::InsertRow { after: true })
    );
    let action = classify_command_id("table_column_add", None)
        .unwrap()
        .expect("mapped");
    assert_eq!(
        action.intent,
        RichIntent::Table(TableAction::InsertColumn { after: true })
    );
    let action = classify_command_id("table_column_left", None)
        .unwrap()
        .expect("mapped");
    assert_eq!(
        action.intent,
        RichIntent::Table(TableAction::MoveColumn {
            direction: RowColDirection::Left
        })
    );
    let action = classify_command_id("table_row_down", None)
        .unwrap()
        .expect("mapped");
    assert_eq!(
        action.intent,
        RichIntent::Table(TableAction::MoveRow {
            direction: RowColDirection::Down
        })
    );
    let action = classify_command_id("table_delete", None)
        .unwrap()
        .expect("mapped");
    assert_eq!(action.intent, RichIntent::Table(TableAction::DeleteTable));
    let action = classify_command_id("dup_row", None)
        .unwrap()
        .expect("mapped");
    assert_eq!(action.intent, RichIntent::Table(TableAction::DuplicateRow));
}

#[test]
fn classify_table_insert_default_and_arg() {
    let action = classify_command_id("handle_table", None)
        .unwrap()
        .expect("mapped");
    assert_eq!(
        action.intent,
        RichIntent::Table(TableAction::InsertTable {
            rows: 2,
            cols: 2,
            with_header: true
        })
    );
    let action = classify_command_id("handle_table", Some("3:4:0"))
        .unwrap()
        .expect("mapped");
    assert_eq!(
        action.intent,
        RichIntent::Table(TableAction::InsertTable {
            rows: 3,
            cols: 4,
            with_header: false
        })
    );
}

#[test]
fn classify_codebox_actions() {
    let action = classify_command_id("handle_codebox", None)
        .unwrap()
        .expect("mapped");
    assert_eq!(action.intent, RichIntent::Codebox(CodeboxAction::Insert));
    let action = classify_command_id("codebox_delete", None)
        .unwrap()
        .expect("mapped");
    assert_eq!(action.intent, RichIntent::Codebox(CodeboxAction::Delete));
    let action = classify_command_id("codebox_delete_keeping_text", None)
        .unwrap()
        .expect("mapped");
    assert_eq!(
        action.intent,
        RichIntent::Codebox(CodeboxAction::DeleteKeepingText)
    );
}

#[test]
fn classify_object_actions() {
    let cases = [
        ("handle_image", ObjectAction::InsertImage),
        ("handle_latex", ObjectAction::InsertLatex),
        ("handle_embfile", ObjectAction::InsertEmbFile),
        ("handle_link", ObjectAction::InsertLink),
        ("handle_anchor", ObjectAction::InsertAnchor),
        ("insert_toc", ObjectAction::InsertToc),
        ("insert_timestamp", ObjectAction::InsertTimestamp),
        ("insert_special_char", ObjectAction::InsertSpecialChar),
    ];
    for (id, expected) in cases {
        let action = classify_command_id(id, None).unwrap().expect("mapped");
        assert_eq!(action.intent, RichIntent::Object(expected), "{id}");
    }
}

#[test]
fn classify_text_transforms() {
    let action = classify_command_id("strip_trail_spaces", None)
        .unwrap()
        .expect("mapped");
    assert_eq!(
        action.intent,
        RichIntent::TextTransform(TextTransform::TrimTrailingWhitespace)
    );
    let action = classify_command_id("repl_tabs_spaces", None)
        .unwrap()
        .expect("mapped");
    assert_eq!(
        action.intent,
        RichIntent::TextTransform(TextTransform::TabsToSpaces)
    );
    let action = classify_command_id("case_down", None)
        .unwrap()
        .expect("mapped");
    assert_eq!(
        action.intent,
        RichIntent::TextTransform(TextTransform::Lowercase)
    );
    let action = classify_command_id("case_up", None)
        .unwrap()
        .expect("mapped");
    assert_eq!(
        action.intent,
        RichIntent::TextTransform(TextTransform::Uppercase)
    );
    let action = classify_command_id("case_tggl", None)
        .unwrap()
        .expect("mapped");
    assert_eq!(
        action.intent,
        RichIntent::TextTransform(TextTransform::ToggleCase)
    );
}

#[test]
fn unknown_command_id_returns_none() {
    assert!(classify_command_id("act_undo", None).unwrap().is_none());
    assert!(classify_command_id("find_in_node", None).unwrap().is_none());
    assert!(
        classify_command_id("does_not_exist", None)
            .unwrap()
            .is_none()
    );
}

#[test]
fn blocked_commands_return_blocked_error() {
    for (id, dep) in [
        ("exec_code_all", "B1"),
        ("exec_code_los", "B1"),
        ("spellcheck_toggle", "B3"),
        ("cut_plain", "B2"),
        ("copy_plain", "B2"),
        ("paste_plain", "B2"),
        ("table_cut", "B2"),
        ("table_copy", "B2"),
        ("table_export", "B5"),
    ] {
        let err = classify_command_id(id, None).unwrap_err();
        assert_eq!(err, RichOpError::Blocked(dep.to_string()), "{id}");
    }
}

#[test]
fn invalid_table_arguments_rejected() {
    let err = classify_command_id("handle_table", Some("abc")).unwrap_err();
    assert!(matches!(err, RichOpError::InvalidArgument { .. }));
    let err = classify_command_id("handle_table", Some("99999999999999999999")).unwrap_err();
    assert!(matches!(err, RichOpError::InvalidArgument { .. }));
    let err = classify_command_id("handle_table", Some("3:4:2")).unwrap_err();
    assert!(matches!(err, RichOpError::InvalidArgument { .. }));
}

#[test]
fn describe_blocked_covers_known_keys() {
    for key in [
        "B1",
        "terminal",
        "B2",
        "clipboard",
        "B3",
        "spellcheck",
        "B4",
        "B5",
        "B6",
        "B7",
        "B8",
        "open-url",
    ] {
        assert!(!describe_blocked(key).is_empty(), "{key}");
    }
    assert_eq!(describe_blocked("B1"), describe_blocked("terminal"));
    // 未知键返回静态兜底文案，不 panic。
    assert!(!describe_blocked("XYZ").is_empty());
}

#[test]
fn error_display_non_empty() {
    let err = RichOpError::MissingTarget;
    assert!(!err.to_string().is_empty());
    let err = RichOpError::Unsupported("x".to_string());
    assert!(!err.to_string().is_empty());
}

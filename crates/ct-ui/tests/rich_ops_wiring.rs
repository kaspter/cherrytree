//! T10.6 headless wiring assertions for the M10 rich-content integration.
//!
//! These pin the display-free contract the shell dispatch path relies on:
//! - the three case-conversion commands are registered with their upstream
//!   accelerators;
//! - the M10 wired command ids reach the router as `Ready`, while dialog-scope
//!   and blocked commands stay `Pending` / `Blocked`;
//! - [`ct_ui::rich_ops`] classification maps representative ids to the intents
//!   the shell dispatches against the editable pane;
//! - the core-level text-transform write-back preserves spans, justification
//!   and anchored objects.
//!
//! Real GPUI attachment, keystrokes and save/reopen persistence are exercised
//! by `crates/ct-ui/scripts/m10_e2e.sh` under Xvfb; this crate is built without
//! the gpui-kit `test-support` feature, so no `TestAppContext` is available.

#![forbid(unsafe_code)]

use ct_core::{Block, NodeContent, TextSpan};
use ct_ui::commands::CommandRegistry;
use ct_ui::doc_session::DocSession;
use ct_ui::rich_ops::{
    CharFormatAction, ListAction, ParagraphAction, RichIntent, RichOpError, TableAction,
    TextTransform, classify_command_id,
};
use ct_ui::wiring::{Availability, CommandRouter, READY_IDS, RuntimeSensitivity};

fn registry() -> CommandRegistry {
    CommandRegistry::builtin().expect("builtin registry parses")
}

fn router(sensitivity: RuntimeSensitivity) -> CommandRouter {
    CommandRouter::new(registry(), sensitivity)
}

// ---------- Registry: case conversion commands ----------

#[test]
fn case_conversion_commands_registered_with_upstream_bindings() {
    let registry = registry();

    let down = registry.by_id("case_down").expect("case_down registered");
    assert_eq!(down.label, "Lower Case");
    assert_eq!(down.binding.as_ref().unwrap().key, "w");
    assert!(down.binding.as_ref().unwrap().modifiers.control);
    assert!(!down.binding.as_ref().unwrap().modifiers.shift);

    let up = registry.by_id("case_up").expect("case_up registered");
    assert_eq!(up.label, "Upper Case");
    assert!(up.binding.as_ref().unwrap().modifiers.control);
    assert!(up.binding.as_ref().unwrap().modifiers.shift);

    let toggle = registry.by_id("case_tggl").expect("case_tggl registered");
    assert_eq!(toggle.label, "Toggle Case");
    assert!(toggle.binding.as_ref().unwrap().modifiers.control);
    assert_eq!(toggle.binding.as_ref().unwrap().key, "g");
}

// ---------- Router readiness projection ----------

#[test]
fn m10_wired_ids_are_ready() {
    let ready: std::collections::HashSet<&str> = READY_IDS.iter().copied().collect();
    for id in [
        "fmt_subscript",
        "fmt_superscript",
        "fmt_h1",
        "fmt_h3",
        "fmt_h6",
        "fmt_justify_center",
        "fmt_justify_fill",
        "fmt_indent",
        "fmt_unindent",
        "insert_horiz_rule",
        "handle_bull_list",
        "handle_num_list",
        "handle_todo_list",
        "handle_table",
        "table_row_add",
        "table_row_delete",
        "table_column_add",
        "handle_codebox",
        "strip_trail_spaces",
        "repl_tabs_spaces",
        "case_down",
        "case_up",
        "case_tggl",
    ] {
        assert!(ready.contains(id), "M10 wired id not ready: {id}");
    }
}

#[test]
fn dialog_and_blocked_scope_ids_stay_pending() {
    let router = router(RuntimeSensitivity {
        document_open: true,
        node_editable: true,
    });
    // Property / insertion dialogs are M11; they must not light up as Ready.
    for id in [
        "handle_image",
        "handle_latex",
        "handle_embfile",
        "handle_link",
        "handle_anchor",
        "codebox_change_properties",
        "codebox_delete",
        "fmt_color_fg",
        "fmt_color_bg",
        "fmt_clone",
        "fmt_latest",
        "table_export",
    ] {
        assert_eq!(
            router.availability(id),
            Availability::Pending,
            "{id} must stay pending"
        );
    }
}

#[test]
fn m10_ready_ids_are_enabled_on_editable_node() {
    let router = router(RuntimeSensitivity {
        document_open: true,
        node_editable: true,
    });
    for id in [
        "fmt_bold",
        "fmt_h2",
        "handle_bull_list",
        "handle_table",
        "case_tggl",
    ] {
        assert_eq!(router.availability(id), Availability::Enabled, "{id}");
    }
}

#[test]
fn editable_gate_blocks_m10_edit_commands_on_readonly_node() {
    let router = router(RuntimeSensitivity {
        document_open: true,
        node_editable: false,
    });
    for id in ["fmt_bold", "handle_table", "case_down"] {
        assert_eq!(router.availability(id), Availability::Disabled, "{id}");
    }
}

// ---------- rich_ops classification ----------

#[test]
fn classify_char_and_paragraph_intents() {
    let action = classify_command_id("fmt_superscript", None)
        .unwrap()
        .expect("mapped");
    assert_eq!(
        action.intent,
        RichIntent::Char(CharFormatAction::Superscript)
    );

    let action = classify_command_id("fmt_h4", None)
        .unwrap()
        .expect("mapped");
    assert_eq!(
        action.intent,
        RichIntent::Paragraph(ParagraphAction::Heading(Some(4)))
    );

    let action = classify_command_id("handle_todo_list", None)
        .unwrap()
        .expect("mapped");
    assert_eq!(action.intent, RichIntent::List(ListAction::Checklist));
}

#[test]
fn classify_table_and_transform_intents() {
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

    let action = classify_command_id("table_row_add", None)
        .unwrap()
        .expect("mapped");
    assert_eq!(
        action.intent,
        RichIntent::Table(TableAction::InsertRow { after: true })
    );

    let action = classify_command_id("case_down", None)
        .unwrap()
        .expect("mapped");
    assert_eq!(
        action.intent,
        RichIntent::TextTransform(TextTransform::Lowercase)
    );
}

#[test]
fn blocked_ids_report_blocked_dependency() {
    for (id, dep) in [
        ("cut_plain", "B2"),
        ("exec_code_all", "B1"),
        ("spellcheck_toggle", "B3"),
    ] {
        let err = classify_command_id(id, None).unwrap_err();
        let is_blocked = match &err {
            RichOpError::Blocked(d) => d == dep,
            _ => false,
        };
        assert!(is_blocked, "{id}: {err:?}");
    }
}

#[test]
fn non_rich_ids_fall_through_to_existing_paths() {
    assert!(classify_command_id("act_undo", None).unwrap().is_none());
    assert!(classify_command_id("find_in_node", None).unwrap().is_none());
}

// ---------- Core-level text transform write-back ----------

fn content_with_spans() -> NodeContent {
    NodeContent {
        blocks: vec![Block::new(
            None,
            vec![TextSpan::plain("AbC "), TextSpan::plain("DeF  ")],
        )],
        anchors: Vec::new(),
    }
}

#[test]
fn transform_lowercase_preserves_spans() {
    let transformed =
        DocSession::transform_node_content(&content_with_spans(), TextTransform::Lowercase, 4);
    let block = &transformed.blocks[0];
    assert_eq!(block.spans.len(), 2);
    assert_eq!(block.spans[0].text, "abc ");
    assert_eq!(block.spans[1].text, "def  ");
}

#[test]
fn transform_trim_trailing_whitespace_last_span() {
    let transformed = DocSession::transform_node_content(
        &content_with_spans(),
        TextTransform::TrimTrailingWhitespace,
        4,
    );
    let block = &transformed.blocks[0];
    assert_eq!(block.spans[0].text, "AbC ");
    assert_eq!(block.spans[1].text, "DeF");
}

#[test]
fn transform_tabs_to_spaces_per_span() {
    let content = NodeContent {
        blocks: vec![Block::new(None, vec![TextSpan::plain("a\tb\t")])],
        anchors: Vec::new(),
    };
    let transformed = DocSession::transform_node_content(&content, TextTransform::TabsToSpaces, 4);
    assert_eq!(transformed.blocks[0].spans[0].text, "a    b    ");
}

#[test]
fn transform_spaces_to_tabs_folds_leading_only() {
    let content = NodeContent {
        blocks: vec![Block::new(None, vec![TextSpan::plain("    foo bar")])],
        anchors: Vec::new(),
    };
    let transformed = DocSession::transform_node_content(&content, TextTransform::SpacesToTabs, 4);
    assert_eq!(transformed.blocks[0].spans[0].text, "\tfoo bar");
}

#[test]
fn transform_preserves_anchored_objects() {
    let mut content = content_with_spans();
    // Anchors are address-only metadata; the transform must not drop them.
    content
        .anchors
        .push(ct_core::AnchoredObject::CodeBox(ct_core::CodeBox {
            char_offset: 0,
            justification: ct_core::Justification::Left,
            text: "fn main() {}".to_string(),
            syntax: "c".to_string(),
            width: 0,
            height: 0,
            width_in_pixels: false,
            highlight_brackets: false,
            show_line_numbers: false,
        }));
    let transformed = DocSession::transform_node_content(&content, TextTransform::Uppercase, 4);
    assert_eq!(transformed.anchors.len(), 1);
    assert_eq!(transformed.blocks[0].spans[0].text, "ABC ");
}

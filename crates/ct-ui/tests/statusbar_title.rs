//! T8.4 headless integration tests: independent status-bar model and window
//! title derivation.
//!
//! Both components are display-free: no GPUI entity, window or subprocess is
//! constructed here. The status-bar covers section order, config switches,
//! timestamp formatting and i18n fallback; the title bar covers the dirty
//! `*` prefix, file name / directory segments, brand suffix, menubar hint and
//! the ShellState lifecycle feed.

#![forbid(unsafe_code)]

use ct_core::{
    Block, Document, NodeContent, NodeData, NodeEntry, NodeId, NodeTree, PLAIN_TEXT_SYNTAX,
    RICH_TEXT_SYNTAX, TextSpan,
};
use ct_storage::config::ConfigFile;
use ct_ui::config::UiConfig;
use ct_ui::i18n::{I18n, StdEnv};
use ct_ui::lifecycle::DocumentLifecycle;
use ct_ui::shell_state::ShellState;
use ct_ui::statusbar::{
    CursorPos, StatusBarSection, StatusBarViewModel, StatusbarConfig, StatusbarModel,
};
use ct_ui::title_bar::{
    MenubarHint, TitleBrand, TitleConfig, window_title, window_title_for_state,
    window_title_localized,
};
use std::path::PathBuf;

// ---------------------------------------------------------------------------
// Fixtures
// ---------------------------------------------------------------------------

fn rich_node(name: &str, text: &str) -> NodeEntry {
    let mut data = NodeData::new(name);
    data.syntax = RICH_TEXT_SYNTAX.to_string();
    let content = NodeContent {
        blocks: vec![Block {
            spans: vec![TextSpan::plain(text)],
            ..Default::default()
        }],
        ..Default::default()
    };
    NodeEntry::new(data, content)
}

fn plain_node(name: &str) -> NodeEntry {
    let mut data = NodeData::new(name);
    data.syntax = PLAIN_TEXT_SYNTAX.to_string();
    NodeEntry::new(data, NodeContent::default())
}

fn build_doc() -> Document {
    let mut tree = NodeTree::new();
    tree.append_child(
        NodeId::ROOT,
        NodeId::new(1),
        rich_node("Root", "alpha beta gamma"),
    )
    .unwrap();
    tree.append_child(NodeId::new(1), NodeId::new(2), plain_node("Child"))
        .unwrap();
    tree.append_child(NodeId::new(2), NodeId::new(3), plain_node("Grandchild"))
        .unwrap();
    Document {
        tree,
        ..Default::default()
    }
}

fn dated_rich_node() -> (Document, NodeId) {
    let mut tree = NodeTree::new();
    let mut data = NodeData::new("n");
    data.syntax = RICH_TEXT_SYNTAX.to_string();
    data.tags = "a,b".to_string();
    data.ts_creation = 1_564_836_930; // 2019-08-03 12:55:30 UTC
    data.ts_last_save = 1_565_008_774;
    tree.append_child(
        NodeId::ROOT,
        NodeId::new(1),
        NodeEntry::new(data, NodeContent::default()),
    )
    .unwrap();
    (
        Document {
            tree,
            ..Default::default()
        },
        NodeId::new(1),
    )
}

fn test_brand() -> TitleBrand {
    TitleBrand {
        label: "CherryTree".to_string(),
        version: "1.7.4".to_string(),
    }
}

// ---------------------------------------------------------------------------
// Status bar: sections, order and switches
// ---------------------------------------------------------------------------

#[test]
fn statusbar_no_selection_is_a_bare_bare_message() {
    let doc = build_doc();
    let cfg = StatusbarConfig::default();

    let sections = ct_ui::statusbar::node_info_sections(&doc, None, &cfg);
    assert_eq!(sections.len(), 1);
    assert!(sections[0].label.is_empty());
    assert_eq!(sections[0].value, "No Node is Selected");
    assert_eq!(
        ct_ui::statusbar::node_info_text(&doc, None, &cfg),
        "No Node is Selected"
    );

    let missing = ct_ui::statusbar::node_info_sections(&doc, Some(NodeId::new(99)), &cfg);
    assert_eq!(missing.len(), 1);
    assert_eq!(missing[0].value, "No Node is Selected");
}

#[test]
fn statusbar_sections_fixed_order() {
    let (doc, id) = dated_rich_node();
    let cfg = StatusbarConfig {
        spell_check_on: true,
        spell_check_lang: "en_US".to_string(),
        ..Default::default()
    };
    let sections = ct_ui::statusbar::node_info_sections(&doc, Some(id), &cfg);

    let labels: Vec<&str> = sections.iter().map(|s| s.label.as_str()).collect();
    assert_eq!(
        labels,
        vec![
            "Node Type",
            "Tags",
            "Spell Check",
            "Word Count",
            "Date Created",
            "Date Modified",
            "Subnodes"
        ]
    );
    assert!(
        sections
            .iter()
            .find(|s| s.label == "Subnodes")
            .expect("subnodes section")
            .value
            .contains("0")
    );
}

#[test]
fn statusbar_config_toggles_skip_sections() {
    let doc = build_doc();
    let cfg = StatusbarConfig {
        word_count_on: false,
        spell_check_on: true,
        spell_check_lang: "fr".to_string(),
        ..Default::default()
    };
    let text = ct_ui::statusbar::node_info_text(&doc, Some(NodeId::new(1)), &cfg);
    assert!(!text.contains("Word Count:"));
    // Spell check is only rendered for text nodes; node 1 is rich text, so the
    // language segment appears.
    assert!(text.contains("Spell Check: fr"));
}

#[test]
fn statusbar_timestamp_format_override() {
    let (doc, id) = dated_rich_node();
    let cfg = StatusbarConfig {
        timestamp_format: "%Y-%m-%d".to_string(),
        ..Default::default()
    };
    let text = ct_ui::statusbar::node_info_text(&doc, Some(id), &cfg);
    assert!(text.contains("Date Created: 2019-08-03"));
    assert!(text.contains("Date Modified: 2019-08-05"));
}

#[test]
fn statusbar_word_count_and_subnodes() {
    let doc = build_doc();
    let cfg = StatusbarConfig::default();
    let sections = ct_ui::statusbar::node_info_sections(&doc, Some(NodeId::new(1)), &cfg);
    let value = |label: &str| {
        sections
            .iter()
            .find(|s| s.label == label)
            .map(|s| s.value.as_str())
            .expect(label)
    };
    assert_eq!(value("Word Count"), "3");
    assert_eq!(value("Subnodes"), "1/2");
}

// ---------------------------------------------------------------------------
// Status bar: i18n fallback
// ---------------------------------------------------------------------------

#[test]
fn statusbar_i18n_english_identity_fallback() {
    let i18n = I18n::new(Some("en"), &StdEnv).expect("en locale builds");
    let doc = build_doc();
    let cfg = StatusbarConfig::default();
    let text = ct_ui::statusbar::node_info_text_localized(&doc, Some(NodeId::new(1)), &cfg, &i18n);
    assert!(text.starts_with("Node Type: Rich Text"));
}

#[test]
fn statusbar_i18n_chinese_localized_labels() {
    let i18n = I18n::new(Some("zh_CN"), &StdEnv).expect("zh_CN catalog parses");
    let (doc, id) = dated_rich_node();
    let cfg = StatusbarConfig::default();
    let sections = ct_ui::statusbar::node_info_sections_localized(&doc, Some(id), &cfg, &i18n);
    let labels: Vec<&str> = sections.iter().map(|s| s.label.as_str()).collect();
    assert!(labels.contains(&"节点类型"));
    assert!(labels.contains(&"标签"));
    assert!(labels.contains(&"字数"));
    assert!(labels.contains(&"创建日期"));
    assert!(labels.contains(&"修改日期"));
    assert!(labels.contains(&"子节点"));
}

#[test]
fn statusbar_i18n_missing_entry_falls_back_to_msgid() {
    let i18n = I18n::new(Some("zh_CN"), &StdEnv).expect("zh_CN catalog parses");
    assert_eq!(
        i18n.tr("Definitely Not A Catalog Key"),
        "Definitely Not A Catalog Key"
    );
}

// ---------------------------------------------------------------------------
// Status bar: cursor model and view model
// ---------------------------------------------------------------------------

#[test]
fn statusbar_cursor_label_dedup() {
    let mut model = StatusbarModel::new();
    let (label, changed) = model.update_cursor(Some(CursorPos { row: 0, col: 4 }));
    assert!(changed);
    assert_eq!(label, " (0,4)");
    let (_, changed) = model.update_cursor(Some(CursorPos { row: 0, col: 4 }));
    assert!(!changed);
    assert_eq!(ct_ui::statusbar::cursor_label(None), "");
}

#[test]
fn statusbar_view_model_tracks_visibility() {
    let visible_cfg = StatusbarConfig::default();
    let hidden_cfg = StatusbarConfig {
        statusbar_visible: false,
        ..Default::default()
    };
    let doc = build_doc();
    let info = ct_ui::statusbar::node_info_text(&doc, Some(NodeId::new(1)), &visible_cfg);

    let on = StatusBarViewModel::from_parts(&visible_cfg, " (0,4)".to_string(), info.clone());
    assert!(on.is_visible());
    assert_eq!(on.cursor_label, " (0,4)");
    assert_eq!(on.node_info, info);

    let off = StatusBarViewModel::from_parts(&hidden_cfg, String::new(), info);
    assert!(!off.is_visible());
}

#[test]
fn statusbar_config_from_file_overrides() {
    let file = ConfigFile::parse_str(
        "[state]\nstatusbar_visible=false\n[misc]\nword_cnt=false\n[editor]\nenable_spell_check=true\nspell_check_lang=fr\ntimestamp_format=%Y-%m-%d\n",
    )
    .unwrap();
    let cfg = StatusbarConfig::from_file(&file);
    assert!(!cfg.is_visible());
    assert!(!cfg.word_count_on);
    assert!(cfg.spell_check_on);
    assert_eq!(cfg.spell_check_lang, "fr");
    assert_eq!(cfg.timestamp_format, "%Y-%m-%d");
}

#[test]
fn statusbar_section_is_clonable_and_comparable() {
    let a = StatusBarSection {
        label: "Tags".to_string(),
        value: "a,b".to_string(),
    };
    let b = a.clone();
    assert_eq!(a, b);
}

// ---------------------------------------------------------------------------
// Title bar: lifecycle-derived title
// ---------------------------------------------------------------------------

#[test]
fn title_empty_lifecycle_is_brand_only() {
    let life = DocumentLifecycle::new_empty();
    let config = TitleConfig::default();
    let title = window_title(&life, &config, &test_brand(), &MenubarHint::default());
    assert_eq!(title, "CherryTree 1.7.4");
}

#[test]
fn title_opened_clean_includes_name_and_dir() {
    let life = DocumentLifecycle::opened(PathBuf::from("/tmp/report.ctb"));
    let config = TitleConfig::default();
    let title = window_title(&life, &config, &test_brand(), &MenubarHint::default());
    assert_eq!(title, "report.ctb - /tmp - CherryTree 1.7.4");
}

#[test]
fn title_dir_hidden_skips_directory_segment() {
    let life = DocumentLifecycle::opened(PathBuf::from("/tmp/report.ctb"));
    let config = TitleConfig {
        show_doc_dir: false,
    };
    let title = window_title(&life, &config, &test_brand(), &MenubarHint::default());
    assert_eq!(title, "report.ctb - CherryTree 1.7.4");
}

#[test]
fn title_dirty_prefixes_star() {
    let mut life = DocumentLifecycle::opened(PathBuf::from("/tmp/report.ctb"));
    life.mark_modified();
    let config = TitleConfig::default();
    let title = window_title(&life, &config, &test_brand(), &MenubarHint::default());
    assert_eq!(title, "*report.ctb - /tmp - CherryTree 1.7.4");
}

#[test]
fn title_saved_state_clears_prefix_and_keeps_path() {
    let mut life = DocumentLifecycle::opened(PathBuf::from("/tmp/report.ctb"));
    life.mark_modified();
    life.record_saved(Some(PathBuf::from("/tmp/report.ctb")));
    let config = TitleConfig::default();
    let title = window_title(&life, &config, &test_brand(), &MenubarHint::default());
    assert_eq!(title, "report.ctb - /tmp - CherryTree 1.7.4");
}

#[test]
fn title_new_document_has_no_file_segment() {
    let life = DocumentLifecycle::new_document();
    let config = TitleConfig::default();
    let title = window_title(&life, &config, &test_brand(), &MenubarHint::default());
    assert_eq!(title, "CherryTree 1.7.4");
}

#[test]
fn title_menubar_hidden_appends_shortcut_hint() {
    let life = DocumentLifecycle::opened(PathBuf::from("/tmp/report.ctb"));
    let config = TitleConfig::default();
    let hint = MenubarHint {
        visible: false,
        shortcut: Some("F12".to_string()),
    };
    let title = window_title(&life, &config, &test_brand(), &hint);
    assert_eq!(
        title,
        "report.ctb - /tmp - CherryTree 1.7.4 - Show Menubar: F12"
    );
}

#[test]
fn title_menubar_hidden_without_shortcut_defers_segment() {
    let life = DocumentLifecycle::opened(PathBuf::from("/tmp/report.ctb"));
    let config = TitleConfig::default();
    let hint = MenubarHint {
        visible: false,
        shortcut: None,
    };
    let title = window_title(&life, &config, &test_brand(), &hint);
    assert_eq!(title, "report.ctb - /tmp - CherryTree 1.7.4");
}

#[test]
fn title_menubar_hint_localized_in_chinese() {
    let i18n = I18n::new(Some("zh_CN"), &StdEnv).expect("zh_CN catalog parses");
    let life = DocumentLifecycle::opened(PathBuf::from("/tmp/report.ctb"));
    let config = TitleConfig::default();
    let hint = MenubarHint {
        visible: false,
        shortcut: Some("F12".to_string()),
    };
    let title = window_title_localized(&life, &config, &test_brand(), &hint, &i18n);
    assert_eq!(
        title,
        "report.ctb - /tmp - CherryTree 1.7.4 - 显示菜单栏： F12"
    );
}

#[test]
fn title_config_from_file_reads_doc_dir_flag() {
    let file = ConfigFile::parse_str("[misc]\nwin_title_doc_dir=false\n").unwrap();
    let config = TitleConfig::from_file(&file);
    assert!(!config.show_doc_dir);

    let defaults = TitleConfig::default();
    assert!(defaults.show_doc_dir);
}

#[test]
fn title_derived_from_shell_state() {
    let ui = UiConfig::defaults();
    let mut state = ShellState::from_config(&ui, "CherryTree RustCT");
    *state.lifecycle_mut() = DocumentLifecycle::opened(PathBuf::from("/tmp/notes.ctd"));
    state.lifecycle_mut().mark_modified();
    let title = window_title_for_state(&state, &TitleConfig::default(), &test_brand(), None);
    assert_eq!(title, "*notes.ctd - /tmp - CherryTree 1.7.4");

    let mut state = ShellState::from_config(&ui, "CherryTree RustCT");
    *state.lifecycle_mut() = DocumentLifecycle::opened(PathBuf::from("/tmp/notes.ctd"));
    let title = window_title_for_state(
        &state,
        &TitleConfig::default(),
        &test_brand(),
        Some("F12".to_string()),
    );
    // Menubar is visible by default, so the shortcut hint is omitted even when
    // a shortcut label is supplied.
    assert_eq!(title, "notes.ctd - /tmp - CherryTree 1.7.4");
}

#[test]
fn title_dirty_state_comes_from_lifecycle_not_text() {
    // Upstream comment (ct_main_win_file.cc:34): keep the UI in sync with the
    // real dirty state; do not infer it from title text. The prefix is read
    // from `DocumentLifecycle::save_needed()`, never parsed back out of the
    // composed string.
    let mut dirty = DocumentLifecycle::opened(PathBuf::from("/tmp/report.ctb"));
    dirty.mark_modified();
    assert!(dirty.save_needed());
    assert_eq!(dirty.title_prefix(), "*");

    let clean = DocumentLifecycle::opened(PathBuf::from("/tmp/report.ctb"));
    assert!(!clean.save_needed());
    assert_eq!(clean.title_prefix(), "");
}

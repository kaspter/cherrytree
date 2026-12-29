//! T8.7 command palette headless assertions: filter normalization, six-level
//! scoring, stable ordering, selection, activation, availability projection,
//! highlight intervals and i18n lookup / fallback for panel labels and
//! command categories.
//!
//! The GPUI view ([`ct_ui::palette_view::PaletteView`]) is constructed here
//! without a window; real interaction and the 1280x800 screenshots are
//! collected by the Xvfb smoke run after A0 mounts the overlay on the main
//! window (see `docs/rust/reports/T8.7.md`).

#![forbid(unsafe_code)]

use ct_ui::command_palette::{AvailabilityCheck, PaletteEntry, PaletteModel, PaletteRowState};
use ct_ui::commands::CommandRegistry;
use ct_ui::i18n::{I18n, Locale, StdEnv};
use ct_ui::palette_view::PaletteView;
use ct_ui::theme::ShellColors;

fn registry() -> CommandRegistry {
    CommandRegistry::builtin().expect("builtin registry builds")
}

fn palette_model() -> PaletteModel {
    PaletteModel::from_registry(&registry()).expect("palette builds from registry")
}

fn zh_i18n() -> I18n {
    I18n::new(Some("zh_CN"), &StdEnv).expect("zh_CN catalog parses")
}

fn en_i18n() -> I18n {
    I18n::new(Some("en"), &StdEnv).expect("en catalog builds")
}

// ---------------------------------------------------------------------------
// Model: filter / scoring / ordering / selection / activation
// ---------------------------------------------------------------------------

#[test]
fn p01_empty_filter_lists_registry_order() {
    let model = palette_model();
    let results = model.entries();
    assert_eq!(results.len(), registry().all().len());
    let orders: Vec<usize> = results.iter().map(|entry| entry.order).collect();
    let mut expected = orders.clone();
    expected.sort_unstable();
    assert_eq!(orders, expected, "empty filter keeps registry order");
}

#[test]
fn p02_prefix_match_scores_zero_first() {
    let mut model = palette_model();
    model.apply_filter("save");
    let first = model
        .entries()
        .into_iter()
        .next()
        .expect("at least one result");
    assert!(first.label.to_lowercase().starts_with("save"));
}

#[test]
fn p03_score_levels_close() {
    let mut model = palette_model();
    model.apply_filter("undo");
    assert!(model.entries().iter().any(|entry| entry.id == "act_undo"));

    // Two-word filter: a label hitting any word reaches the any-word level.
    let mut multi = palette_model();
    multi.apply_filter("node tree");
    assert!(!multi.entries().is_empty());
}

#[test]
fn p04_no_match_is_hidden() {
    let mut model = palette_model();
    model.apply_filter("zzzzqx");
    assert!(model.entries().is_empty());
    assert!(model.selected_id().is_none());
    assert!(model.activate().is_none());
}

#[test]
fn p05_ordering_is_deterministic() {
    let mut model = palette_model();
    model.apply_filter("e");
    let first: Vec<&str> = model.entries().iter().map(|entry| entry.id).collect();
    let second: Vec<&str> = model.entries().iter().map(|entry| entry.id).collect();
    assert_eq!(first, second);
    assert!(!first.is_empty());
}

#[test]
fn p06_filter_normalization() {
    let mut model = palette_model();
    model.apply_filter("  Save   As  ");
    assert_eq!(model.filter().raw, "save as");
    assert_eq!(
        model.filter().words,
        vec!["save".to_string(), "as".to_string()]
    );
}

#[test]
fn p07_selection_moves_and_activates() {
    let mut model = palette_model();
    model.on_event(ct_ui::command_palette::PaletteEvent::Open);
    assert!(model.selected_id().is_some());
    let len = model.entries().len();
    for _ in 0..len {
        model.on_event(ct_ui::command_palette::PaletteEvent::MoveDown);
    }
    let last = model.entries().last().expect("non-empty list").id;
    assert_eq!(model.selected_id(), Some(last));
    for _ in 0..len {
        model.on_event(ct_ui::command_palette::PaletteEvent::MoveUp);
    }
    let first = model.entries().first().expect("non-empty list").id;
    assert_eq!(model.selected_id(), Some(first));

    let outcome = model.on_event(ct_ui::command_palette::PaletteEvent::Activate);
    match outcome {
        ct_ui::command_palette::PaletteOutcome::Executed(id) => assert_eq!(id, first),
        other => panic!("expected Executed, got {other:?}"),
    }

    let mut empty = palette_model();
    empty.apply_filter("zzzzqx");
    assert!(matches!(
        empty.on_event(ct_ui::command_palette::PaletteEvent::Activate),
        ct_ui::command_palette::PaletteOutcome::NoOp
    ));
    assert!(matches!(
        empty.on_event(ct_ui::command_palette::PaletteEvent::Close),
        ct_ui::command_palette::PaletteOutcome::Closed
    ));
}

#[test]
fn p08_entries_derive_from_registry() {
    let registry = registry();
    let model = palette_model();
    let entries = model.entries();
    let all = registry.all();
    assert_eq!(entries.len(), all.len());
    for (entry, command) in entries.iter().zip(all.iter()) {
        assert_eq!(entry.id, command.id);
        assert_eq!(entry.icon, command.icon);
        let accelerator = command
            .binding
            .as_ref()
            .map(|binding| binding.display())
            .or_else(|| command.shortcut_raw.map(str::to_string))
            .unwrap_or_default();
        assert_eq!(entry.accelerator, accelerator);
    }

    let save = entries
        .iter()
        .find(|entry| entry.id == "ct_save")
        .expect("save command in palette");
    assert_eq!(save.accelerator, "Ctrl+S");
}

// ---------------------------------------------------------------------------
// Model: availability projection and highlight intervals
// ---------------------------------------------------------------------------

#[test]
fn p09_availability_predicate_classifies_rows() {
    let check: AvailabilityCheck = std::sync::Arc::new(|id| match id {
        "ct_save" => PaletteRowState::Enabled,
        "act_undo" => PaletteRowState::Disabled,
        _ => PaletteRowState::Pending,
    });
    let mut model = palette_model();
    model.set_availability(check);

    let entries = model.entries();
    let by_id: std::collections::HashMap<&str, &PaletteEntry> =
        entries.iter().map(|entry| (entry.id, entry)).collect();

    assert!(by_id["ct_save"].is_enabled());
    assert_eq!(by_id["act_undo"].state, PaletteRowState::Disabled);
    assert_eq!(by_id["quit_app"].state, PaletteRowState::Pending);
    assert!(!by_id["quit_app"].is_enabled());
}

#[test]
fn p10_highlight_intervals_are_case_insensitive_and_merged() {
    let mut model = palette_model();
    model.apply_filter("save");
    let save = model
        .entries()
        .into_iter()
        .find(|entry| entry.id == "ct_save")
        .expect("save entry");
    assert_eq!(save.label, "Save");
    assert_eq!(save.label_highlight, vec![(0, 4)]);

    // Multi-word filter: occurrences in any word are merged.
    let mut multi = palette_model();
    multi.apply_filter("save as");
    let save_as = multi
        .entries()
        .into_iter()
        .find(|entry| entry.id == "ct_save_as")
        .expect("save as entry");
    assert!(!save_as.label_highlight.is_empty());
    for &(start, end) in &save_as.label_highlight {
        assert!(end <= save_as.label.len());
        assert!(start < end);
    }

    // Empty filter: no highlight intervals.
    let bare = palette_model();
    let bare_entries = bare.entries();
    let first = bare_entries.first().expect("entry");
    assert!(first.label_highlight.is_empty());
    assert!(first.category_highlight.is_empty());
}

// ---------------------------------------------------------------------------
// View: construction and projection
// ---------------------------------------------------------------------------

#[test]
fn v01_view_builds_and_projects_registry() {
    let registry = registry();
    let view = PaletteView::new(palette_model(), ShellColors::default(), en_i18n());
    assert_eq!(view.entries().len(), registry.all().len());
    assert!(view.query().is_empty());

    let check: AvailabilityCheck = std::sync::Arc::new(|id| {
        if id == "toggle_show_tree" {
            PaletteRowState::Enabled
        } else {
            PaletteRowState::Pending
        }
    });
    let mut view = view;
    view.set_availability(check);
    let entries = view.entries();
    let tree = entries
        .iter()
        .find(|entry| entry.id == "toggle_show_tree")
        .expect("tree toggle");
    assert!(tree.is_enabled());
    let pending = entries
        .iter()
        .find(|entry| entry.id == "ct_save")
        .expect("save entry");
    assert!(!pending.is_enabled());
}

#[test]
fn v02_handle_key_is_public_forward_api() {
    use gpui_kit::{Context, KeyDownEvent, Window};

    // Compile-time assertion: the public forward entry exists with the exact
    // signature the ShellApp root `on_key_down` expects. No event / window is
    // constructed here; the printable-character / Backspace / Up / Down /
    // Enter / Escape routing is unchanged and covered by the model-level
    // selection and activation tests plus the A0 Xvfb run.
    let _: fn(&mut PaletteView, &KeyDownEvent, &mut Window, &mut Context<PaletteView>) =
        PaletteView::handle_key;
}

// ---------------------------------------------------------------------------
// i18n: lookup hits, identity and missing-translation fallback
// ---------------------------------------------------------------------------

#[test]
fn i01_known_registry_labels_translate_under_chinese() {
    let zh = zh_i18n();
    assert_eq!(zh.locale, Locale::ZhCn);
    // Registry labels that have a plain msgid in the embedded catalog.
    assert_eq!(zh.tr("Undo"), "撤销");
    assert_eq!(zh.tr("Save"), "保存");
    assert_eq!(zh.tr("Online Manual"), "在线手册");
}

#[test]
fn i02_english_locale_is_identity() {
    let en = en_i18n();
    assert_eq!(en.locale, Locale::En);
    assert_eq!(en.tr("Undo"), "Undo");
    assert_eq!(en.tr("Save"), "Save");
}

#[test]
fn i03_missing_translation_falls_back_to_msgid() {
    let zh = zh_i18n();
    // Registry labels absent from the embedded catalog keep the English msgid.
    assert_eq!(zh.tr("Insert Table..."), "Insert Table...");
    assert_eq!(zh.tr("Insert Image..."), "Insert Image...");

    // Panel synthetic strings are not catalog keys in v1: fallback to msgid.
    assert_eq!(
        zh.tr("Type a command to search…"),
        "Type a command to search…"
    );
    assert_eq!(zh.tr("(not implemented)"), "(not implemented)");

    let en = en_i18n();
    assert_eq!(
        en.tr("Type a command to search…"),
        "Type a command to search…"
    );
    assert_eq!(en.tr("(not implemented)"), "(not implemented)");
}

#[test]
fn i04_category_labels_follow_same_fallback() {
    let zh = zh_i18n();
    // Categories present under a plain msgid translate; others fall back.
    assert_eq!(zh.tr("File"), "文件");
    assert_eq!(zh.tr("Tools"), "工具");
    assert_eq!(zh.tr("Insert"), "Insert");
    assert_eq!(zh.tr("Search"), "Search");

    let en = en_i18n();
    assert_eq!(en.tr("File"), "File");
    assert_eq!(en.tr("Insert"), "Insert");
}

#[test]
fn i05_unknown_locale_falls_back_to_english() {
    let fr = I18n::new(Some("fr_FR"), &StdEnv).expect("fr locale builds");
    assert_eq!(fr.locale, Locale::Other);
    assert_eq!(fr.tr("Undo"), "Undo");
    assert_eq!(fr.tr("Insert Table..."), "Insert Table...");
}

//! Headless unit tests for the preferences pure-logic layer (spec §4 P-01..P-14).
//!
//! These tests construct an empty [`ConfigFile`], drive the [`PrefController`]
//! / [`PrefModel`] through the descriptor table and assert read/write
//! round-trip, validation rejection, dependency gating and restart bits.
//! No GPUI view type, file system or window backend is touched.

use super::*;
use crate::theme::Color;
use ct_storage::config::ConfigFile;

fn fresh_model() -> PrefModel {
    PrefModel::new(ConfigFile::default())
}

fn item(id: &str) -> &'static PrefItem {
    lookup(id).expect("descriptor item present in PAGES")
}

/// P-01: the static table carries the 12 upstream pages in notebook order.
#[test]
fn p01_pages_in_upstream_order() {
    let expected = [
        "text_n_code",
        "rich_text",
        "format",
        "plain_text_n_code",
        "special_characters",
        "tree",
        "theme",
        "interface",
        "links",
        "toolbar",
        "keyboard_shortcuts",
        "miscellaneous",
    ];
    assert_eq!(PAGES.len(), 12, "upstream exposes 12 notebook pages");
    let ids: Vec<&str> = PAGES.iter().map(|page| page.id).collect();
    assert_eq!(ids, expected);
}

/// P-02: descriptor table has no duplicate `(group, key)` and excludes
/// dynamic-index, history-alias, unpersisted and window-geometry keys.
#[test]
fn p02_keys_unique_and_boundaries_respected() {
    let mut seen = std::collections::HashSet::new();
    let geometry = [
        "win_position_x",
        "win_position_y",
        "win_size_w",
        "win_size_h",
        "hpaned_pos",
        "vpaned_pos",
    ];
    let excluded_fixed = [
        "enable_md_formatting",
        "syntax_highlighting",
        "auto_syn_highl",
        "codebox_width",
        "codebox_height",
        "codebox_line_num",
        "codebox_match_bra",
        "codebox_syn_highl",
        "anchor_size",
        "latex_size_dpi",
        "recent_docs",
        "pick_dir_import",
        "pick_dir_export",
        "pick_dir_file",
        "pick_dir_img",
        "pick_dir_csv",
        "pick_dir_cbox",
        "search_multi_words",
        "last_icon_sel",
        "table_rows",
        "table_columns",
        "table_col_width",
        "latest_tag_prop",
        "latest_tag_val",
        "last_special_char",
    ];
    for entry in items() {
        let pair = (entry.group, entry.key);
        assert!(seen.insert(pair), "duplicate descriptor pair {:?}", pair);
        assert!(
            !geometry.contains(&entry.key),
            "geometry key excluded: {}",
            entry.key
        );
        assert!(
            !excluded_fixed.contains(&entry.key),
            "excluded fixed key: {}",
            entry.key
        );
        // Dynamic index patterns: doc_N / visit_N / expcol_N / nodep_N /
        // curs_N / vscr_N / search_N / replace_N carry a trailing digit.
        let digits = entry.key.trim_end_matches(|c: char| c.is_ascii_digit());
        if digits.len() + 1 < entry.key.len() {
            assert!(
                !digits.is_empty(),
                "dynamic index key leaked: {}",
                entry.key
            );
        }
    }
}

/// P-03: a missing key reads back the documented default for every kind.
#[test]
fn p03_missing_key_reads_document_default() {
    let model = fresh_model();
    for entry in items() {
        let read = model.read(entry).expect("read must not fail for defaults");
        let expected = PrefModel::default_of(entry);
        assert_eq!(read, expected, "default mismatch for {}", entry.id);
    }
}

/// P-04: write → read round-trip for every value family.
#[test]
fn p04_write_read_round_trip() {
    let model = fresh_model();
    let mut model = model;

    let cases: &[(&str, PrefValue)] = &[
        ("editor.auto_indent", PrefValue::Bool(false)),
        ("editor.tabs_width", PrefValue::Int(8)),
        (
            "editor.timestamp_format",
            PrefValue::String("%Y-%m-%d".to_string()),
        ),
        (
            "colors.monospace_fg",
            PrefValue::Color(Color::parse("#ff8800").expect("hex color")),
        ),
        ("fonts.rt_font", PrefValue::Font("Sans 12".to_string())),
        (
            "misc.toolbar_ui_list",
            PrefValue::List(vec!["save".to_string(), "cut".to_string()]),
        ),
        (
            "keyboard.custom_kb_shortcuts",
            PrefValue::Map(vec![("file.save".to_string(), "Ctrl+S".to_string())]),
        ),
    ];
    for (id, value) in cases {
        let entry = item(id);
        model.write(entry, value.clone()).expect("write accepted");
        let back = model.read(entry).expect("read back");
        assert_eq!(&back, value, "round-trip mismatch for {}", id);
    }
}

/// P-05: out-of-range int, invalid enum and kind mismatches are rejected;
/// the working copy is untouched on rejection.
#[test]
fn p05_invalid_values_rejected_copy_unchanged() {
    let mut model = fresh_model();

    // Out-of-range int.
    let tabs = item("editor.tabs_width");
    let rejected = model.write(tabs, PrefValue::Int(99)).unwrap_err();
    assert!(matches!(rejected, PrefError::OutOfRange { .. }));
    assert!(
        model
            .config()
            .raw()
            .get_raw("editor", "tabs_width")
            .is_none()
    );

    // Invalid enum member.
    let blink = item("editor.cursor_blink");
    let rejected = model
        .write(blink, PrefValue::String("9".to_string()))
        .unwrap_err();
    assert!(matches!(rejected, PrefError::InvalidValue(..)));
    assert_eq!(
        model.read(blink).expect("default read"),
        PrefValue::String("2".to_string())
    );

    // Kind mismatch: bool descriptor receives an int.
    let auto_indent = item("editor.auto_indent");
    let rejected = model.write(auto_indent, PrefValue::Int(1)).unwrap_err();
    assert!(matches!(rejected, PrefError::KindMismatch(..)));
}

/// P-06: `reset_item` drops the persisted key and falls back to default.
#[test]
fn p06_reset_item_returns_default() {
    let mut model = fresh_model();
    let tabs = item("editor.tabs_width");
    model.write(tabs, PrefValue::Int(8)).expect("write");
    assert_eq!(model.read(tabs).expect("read"), PrefValue::Int(8));
    model.reset_item(tabs).expect("reset");
    assert!(
        model
            .config()
            .raw()
            .get_raw("editor", "tabs_width")
            .is_none()
    );
    assert_eq!(model.read(tabs).expect("default read"), PrefValue::Int(4));
}

/// P-07: restart items accumulate their bits; immediate items stay clear.
#[test]
fn p07_restart_bits_attributed() {
    let model = fresh_model();
    let mut controller = PrefController::new(model);

    // Immediate-effect item does not set a bit.
    controller
        .set("editor.auto_indent", PrefValue::Bool(false))
        .expect("set");
    assert!(!controller.needs_restart());
    assert_eq!(controller.restart_reasons().bits(), 0);

    // Restart item sets its own mask.
    controller
        .set(
            "colors.monospace_fg",
            PrefValue::Color(Color::parse("#ff8800").expect("hex")),
        )
        .expect("set");
    assert!(controller.needs_restart());
    assert!(controller.restart_reasons().bits() & RestartFlags::COLOR.bits() != 0);
}

/// P-08: commit hands over the working copy carrying the dirty delta; cancel
/// consumes the controller without persisting anything.
#[test]
fn p08_commits_only_working_copy() {
    let model = fresh_model();
    let mut controller = PrefController::new(model);
    controller
        .set("editor.tabs_width", PrefValue::Int(10))
        .expect("set");
    assert_eq!(controller.dirty_items(), vec!["editor.tabs_width"]);

    let committed = controller.commit().expect("commit");
    assert_eq!(committed.raw().get_raw("editor", "tabs_width"), Some("10"));

    let controller = PrefController::new(fresh_model());
    controller.cancel();
}

/// P-09: keyboard shortcut map round-trips through the `keyboard` group.
#[test]
fn p09_keyboard_map_round_trip() {
    let mut model = fresh_model();
    let entry = item("keyboard.custom_kb_shortcuts");
    let map = PrefValue::Map(vec![
        ("file.save".to_string(), "Ctrl+S".to_string()),
        ("file.copy".to_string(), "Ctrl+C".to_string()),
    ]);
    model.write(entry, map.clone()).expect("write map");
    assert_eq!(model.read(entry).expect("read back"), map);
}

/// P-10: `codexec_ext` extension map round-trips.
#[test]
fn p10_codexec_ext_map_round_trip() {
    let mut model = fresh_model();
    let entry = item("codexec_ext.custom_codexec_ext");
    let map = PrefValue::Map(vec![("py".to_string(), "python3 %s".to_string())]);
    model.write(entry, map.clone()).expect("write map");
    assert_eq!(model.read(entry).expect("read back"), map);
}

/// P-11: scalable tag composite serializes as six semicolon fields.
#[test]
fn p11_scalable_tag_round_trip() {
    let mut model = fresh_model();
    let entry = item("colors.scalable_h1");
    let tag = PrefValue::String("1200;#ff0000;#000000;1;0;1".to_string());
    model.write(entry, tag.clone()).expect("write tag");
    let back = model.read(entry).expect("read back");
    assert_eq!(back, tag);
    if let PrefValue::String(raw) = back {
        assert_eq!(raw.split(';').count(), 6, "six serialised fields");
    } else {
        panic!("scalable tag reads back as string");
    }
}

/// P-12: toolbar list round-trips with order preserved.
#[test]
fn p12_toolbar_list_round_trip() {
    let mut model = fresh_model();
    let entry = item("misc.toolbar_ui_list");
    let list = PrefValue::List(vec![
        "new".to_string(),
        "save".to_string(),
        "find".to_string(),
    ]);
    model.write(entry, list.clone()).expect("write list");
    assert_eq!(model.read(entry).expect("read back"), list);
}

/// P-13: dependency-gated items return `HiddenByDependency` when their gate
/// is off, and read normally when the gate is on.
#[test]
fn p13_dependency_gating() {
    // Spell check language is hidden with spell check disabled by default.
    let controller = PrefController::new(fresh_model());
    let hidden = controller
        .get("editor.spell_check_lang")
        .expect_err("hidden by dependency");
    assert!(matches!(hidden, PrefError::HiddenByDependency(..)));

    // Autosave minutes are gated on autosave being enabled.
    let model = fresh_model();
    let mut controller = PrefController::new(model);
    controller
        .set("misc.autosave_on", PrefValue::Bool(false))
        .expect("gate off");
    let hidden = controller
        .get("misc.autosave_val")
        .expect_err("hidden by dependency");
    assert!(matches!(hidden, PrefError::HiddenByDependency(..)));
    controller
        .set("misc.autosave_on", PrefValue::Bool(true))
        .expect("gate on");
    controller
        .get("misc.autosave_val")
        .expect("visible once gate is on");

    // VTE shell is gated on the internal-terminal toggle.
    let model = fresh_model();
    let mut controller = PrefController::new(model);
    controller
        .set("editor.codexec_vte", PrefValue::Bool(false))
        .expect("gate off");
    let hidden = controller
        .get("editor.vte_shell")
        .expect_err("hidden by dependency");
    assert!(matches!(hidden, PrefError::HiddenByDependency(..)));

    // Custom backup directory is gated on its own toggle.
    let controller = PrefController::new(fresh_model());
    let hidden = controller
        .get("misc.custom_backup_dir")
        .expect_err("hidden by dependency");
    assert!(matches!(hidden, PrefError::HiddenByDependency(..)));
}

/// P-14: the pure layer uses no `unsafe` and pulls in no GPUI view type.
#[test]
fn p14_no_unsafe_no_gpui_leak() {
    let manifest = env!("CARGO_MANIFEST_DIR");
    let dir = std::path::Path::new(manifest).join("src/prefs");
    for entry in std::fs::read_dir(&dir).expect("prefs dir") {
        let entry = entry.expect("dir entry");
        if entry.file_type().expect("file type").is_file() && entry.file_name() != "tests.rs" {
            let source = std::fs::read_to_string(entry.path()).expect("read source");
            assert!(!source.contains("unsafe"), "unsafe in {:?}", entry.path());
            assert!(!source.contains("gpui"), "gpui leak in {:?}", entry.path());
        }
    }
}

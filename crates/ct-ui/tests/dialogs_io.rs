//! T11.6 headless assertions for the import / export / print / backup dialogs
//! and the built-in path picker.
//!
//! Exercises the display-free state machines and the request mappings without a
//! GPUI window: picker modes, filtering, overwrite confirmation, last-directory
//! memory, field errors on unreadable paths, the twelve importer formats, export
//! scope/option mapping, page-setup validation and the two-step restore
//! confirmation. The real GPUI views are compiled behind their `Render`
//! implementations; interaction and 1280×800 screenshots are collected by the
//! T11.7 Xvfb run.
//!
//! All scratch state lives under `std::env::temp_dir()`; the repository tree is
//! never touched.

#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use ct_core::Document;
use ct_core::NodeId;
use ct_import::ImportFormat;
use ct_storage::backup::BackupPolicy;
use ct_ui::dialogs;
use ct_ui::i18n::{self, I18n, StdEnv};
use ct_ui::import_export;
use ct_ui::theme;

#[path = "../src/dialogs/io_dialogs.rs"]
mod io_dialogs;

static COUNTER: AtomicU64 = AtomicU64::new(0);

/// Unique scratch directory under the system temp dir.
fn scratch(label: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let counter = COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!(
        "ct-t116-{}-{}-{}-{}",
        label,
        std::process::id(),
        nanos,
        counter
    ));
    fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

fn cleanup(dir: &Path) {
    let _ = fs::remove_dir_all(dir);
}

fn i18n() -> I18n {
    I18n::new(None, &StdEnv).expect("default catalog builds")
}

fn write_file(dir: &Path, name: &str, content: &[u8]) -> PathBuf {
    let path = dir.join(name);
    fs::write(&path, content).expect("write scratch file");
    path
}

// ---------------------------------------------------------------------------
// Path picker
// ---------------------------------------------------------------------------

#[test]
fn open_file_picks_existing_file_and_remembers_dir() {
    let dir = scratch("picker-open");
    let file = write_file(&dir, "note.txt", b"hello");

    let mut state = io_dialogs::PathPickerState::new(
        io_dialogs::PathPickerMode::OpenFile,
        Some(dir.clone()),
        Some("*.txt"),
    );
    assert!(state.entries().iter().any(|e| e.name == "note.txt"));

    state.set_filename("note.txt");
    let outcome = state.confirm().expect("confirm accepted");
    match outcome {
        io_dialogs::PathPickerOutcome::Confirmed(path) => assert_eq!(path, file),
        io_dialogs::PathPickerOutcome::Cancelled => panic!("expected confirmed"),
    }
    assert_eq!(state.remembered_dir(), Some(&dir));
    cleanup(&dir);
}

#[test]
fn open_file_missing_path_is_field_error_without_panic() {
    let dir = scratch("picker-missing");
    let mut state = io_dialogs::PathPickerState::new(
        io_dialogs::PathPickerMode::OpenFile,
        Some(dir.clone()),
        None,
    );
    state.set_filename("ghost.txt");
    assert!(state.confirm().is_none());
    assert!(state.error().is_some());
    assert!(state.is_open());
    cleanup(&dir);
}

#[test]
fn open_folder_picks_subdirectory() {
    let dir = scratch("picker-folder");
    let sub = dir.join("notes");
    fs::create_dir_all(&sub).expect("create sub dir");

    let mut state = io_dialogs::PathPickerState::new(
        io_dialogs::PathPickerMode::OpenFolder,
        Some(dir.clone()),
        None,
    );
    state.set_filename("notes");
    let outcome = state.confirm().expect("confirm accepted");
    match outcome {
        io_dialogs::PathPickerOutcome::Confirmed(path) => assert_eq!(path, sub),
        io_dialogs::PathPickerOutcome::Cancelled => panic!("expected confirmed"),
    }
    cleanup(&dir);
}

#[test]
fn save_file_new_path_confirmed_without_overwrite() {
    let dir = scratch("picker-save-new");
    let mut state = io_dialogs::PathPickerState::new(
        io_dialogs::PathPickerMode::SaveFile,
        Some(dir.clone()),
        Some("*.md"),
    );
    state.set_filename("draft.md");
    let outcome = state.confirm().expect("confirm accepted");
    match outcome {
        io_dialogs::PathPickerOutcome::Confirmed(path) => assert_eq!(path, dir.join("draft.md")),
        io_dialogs::PathPickerOutcome::Cancelled => panic!("expected confirmed"),
    }
    assert!(!state.overwrite_approved());
    cleanup(&dir);
}

#[test]
fn save_file_existing_target_requires_overwrite_approval() {
    let dir = scratch("picker-save-exists");
    write_file(&dir, "old.txt", b"existing");

    let mut state = io_dialogs::PathPickerState::new(
        io_dialogs::PathPickerMode::SaveFile,
        Some(dir.clone()),
        None,
    );
    state.set_filename("old.txt");
    assert!(state.confirm().is_none());
    assert!(state.error().unwrap().contains("overwrite"));

    state.approve_overwrite();
    let outcome = state.confirm().expect("second confirm accepted");
    match outcome {
        io_dialogs::PathPickerOutcome::Confirmed(path) => assert_eq!(path, dir.join("old.txt")),
        io_dialogs::PathPickerOutcome::Cancelled => panic!("expected confirmed"),
    }
    cleanup(&dir);
}

#[test]
fn filter_pattern_filters_listed_files() {
    let dir = scratch("picker-filter");
    write_file(&dir, "a.txt", b"a");
    write_file(&dir, "b.md", b"b");

    let state = io_dialogs::PathPickerState::new(
        io_dialogs::PathPickerMode::OpenFile,
        Some(dir.clone()),
        Some("*.txt"),
    );
    let names: Vec<&str> = state.entries().iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, vec!["a.txt"]);
    cleanup(&dir);
}

#[test]
fn unreadable_directory_reports_field_error_and_keeps_empty_list() {
    let missing = std::env::temp_dir().join("ct-t116-does-not-exist-dir");
    let mut state =
        io_dialogs::PathPickerState::new(io_dialogs::PathPickerMode::OpenFolder, None, None);
    state.set_dir(&missing);
    assert!(state.error().is_some());
    assert!(state.entries().is_empty());
}

#[test]
fn navigate_up_and_activate_directory() {
    let dir = scratch("picker-nav");
    let inner = dir.join("inner");
    fs::create_dir_all(&inner).expect("create inner");

    let mut state = io_dialogs::PathPickerState::new(
        io_dialogs::PathPickerMode::OpenFolder,
        Some(dir.clone()),
        None,
    );
    state.activate_selected();
    assert_eq!(state.current_dir(), inner.as_path());
    state.navigate_up();
    assert_eq!(state.current_dir(), dir.as_path());
    cleanup(&dir);
}

#[test]
fn picker_surface_selected_filter_and_mode_titles() {
    let dir = scratch("picker-surface");
    write_file(&dir, "a.txt", b"a");
    write_file(&dir, "b.txt", b"b");

    let mut state = io_dialogs::PathPickerState::new(
        io_dialogs::PathPickerMode::OpenFile,
        Some(dir.clone()),
        Some("*.*"),
    );
    assert_eq!(state.mode().title(), "Open File");
    assert_eq!(state.entries().len(), 2);
    state.move_down();
    assert!(state.selected().is_some());
    state.set_filter("*.txt");
    assert_eq!(state.filter(), "*.txt");
    assert_eq!(state.entries().len(), 2);

    let save = io_dialogs::PathPickerState::new(
        io_dialogs::PathPickerMode::SaveFile,
        Some(dir.clone()),
        None,
    );
    assert_eq!(save.mode().title(), "Save As");
    let folder = io_dialogs::PathPickerState::new(
        io_dialogs::PathPickerMode::OpenFolder,
        Some(dir.clone()),
        None,
    );
    assert_eq!(folder.mode().title(), "Open Folder");
    cleanup(&dir);
}

#[test]
fn picker_view_constructs_and_exposes_state() {
    let dir = scratch("picker-view");
    let state = io_dialogs::PathPickerState::new(
        io_dialogs::PathPickerMode::OpenFile,
        Some(dir.clone()),
        None,
    );
    let mut view = io_dialogs::PathPickerDialog::new(
        "Open File",
        state,
        theme::ShellColors::default(),
        i18n(),
    );
    assert!(view.state().is_open());
    view.set_on_outcome(Arc::new(|_outcome, _window| {}));
    cleanup(&dir);
}

// ---------------------------------------------------------------------------
// Import dialog
// ---------------------------------------------------------------------------

#[test]
fn import_offers_twelve_formats_without_auto() {
    let state = io_dialogs::ImportDialogState::new();
    assert_eq!(state.formats().len(), 12);
    assert!(state.formats().contains(&ImportFormat::Html));
    assert!(state.formats().contains(&ImportFormat::NoteCase));
    assert!(!state.formats().contains(&ImportFormat::Auto));
}

#[test]
fn import_defaults_root_and_auto_encoding() {
    let state = io_dialogs::ImportDialogState::new();
    assert_eq!(state.parent(), io_dialogs::ImportParentChoice::Root);
    assert_eq!(state.encoding(), "auto");
    assert!(!state.overwrite());
}

#[test]
fn import_confirm_maps_to_request_root() {
    let dir = scratch("import-req");
    let source = write_file(&dir, "note.html", b"<p>x</p>");

    let mut state = io_dialogs::ImportDialogState::new();
    state.set_format(ImportFormat::Html);
    state.set_source(source.to_string_lossy().as_ref());
    let outcome = state.confirm().expect("import confirmed");
    match outcome {
        io_dialogs::ImportDialogOutcome::Confirmed(result) => {
            let request = state.to_import_request(None).expect("root request builds");
            assert_eq!(request.format, ImportFormat::Html);
            assert_eq!(request.source, source);
            assert_eq!(request.parent, import_export::ImportParent::Root);
            assert_eq!(result.source, source);
        }
        io_dialogs::ImportDialogOutcome::Cancelled => panic!("expected confirmed"),
    }
    cleanup(&dir);
}

#[test]
fn import_selected_node_parent_requires_node_id() {
    let mut state = io_dialogs::ImportDialogState::new();
    state.set_parent(io_dialogs::ImportParentChoice::SelectedNode);
    state.set_source("note.txt");

    assert!(state.to_import_request(None).is_err());
    let request = state
        .to_import_request(Some(NodeId::new(7)))
        .expect("selected node request builds");
    assert_eq!(
        request.parent,
        import_export::ImportParent::SelectedNode(NodeId::new(7))
    );
}

#[test]
fn import_empty_source_rejected() {
    let mut state = io_dialogs::ImportDialogState::new();
    assert!(state.confirm().is_none());
    assert!(state.error().is_some());
    assert!(state.is_open());
}

#[test]
fn import_unknown_encoding_rejected() {
    let mut state = io_dialogs::ImportDialogState::new();
    state.set_encoding("ibm866");
    assert!(state.error().is_some());
}

#[test]
fn import_surface_setters_and_overwrite() {
    let mut state = io_dialogs::ImportDialogState::new();
    state.select_format(3); // Tomboy
    state.set_overwrite(true);
    assert_eq!(state.format(), ImportFormat::Tomboy);
    assert!(state.overwrite());
}

#[test]
fn import_view_constructs_and_exposes_state() {
    let state = io_dialogs::ImportDialogState::new();
    let mut view =
        io_dialogs::ImportDialog::new("Import", state, theme::ShellColors::default(), i18n());
    assert!(view.state().is_open());
    view.set_on_outcome(Arc::new(|_outcome, _window| {}));
}

// ---------------------------------------------------------------------------
// Export dialog
// ---------------------------------------------------------------------------

#[test]
fn export_defaults_txt_whole_tree_named_headings() {
    let state = io_dialogs::ExportDialogState::new();
    assert_eq!(state.format(), import_export::ExportFormat::Txt);
    assert_eq!(state.scope(), import_export::ExportScope::AllTree);
    assert!(state.include_node_name());
    assert!(!state.overwrite());
}

#[test]
fn export_to_request_maps_format_scope_and_options() {
    let dir = scratch("export-req");
    let mut state = io_dialogs::ExportDialogState::new();
    state.set_target_dir(dir.to_string_lossy().as_ref());
    state.select_format(2); // Pdf
    state.select_scope(1); // NodeAndSubnodes
    state.set_new_node_page(true);
    state.set_overwrite(true);

    let doc = Document::new();
    let request = state
        .to_export_request(&doc, "note.ctd", Some(NodeId::new(3)))
        .expect("request builds");
    assert_eq!(request.format, import_export::ExportFormat::Pdf);
    assert_eq!(request.scope, import_export::ExportScope::NodeAndSubnodes);
    assert_eq!(request.target_dir, dir);
    assert!(request.pdf_options.new_node_page);
    assert!(request.pdf_options.overwrite);
    assert!(request.html_options.include_node_name);
    assert!(request.txt_options.include_node_name);
    cleanup(&dir);
}

#[test]
fn export_empty_target_rejected() {
    let mut state = io_dialogs::ExportDialogState::new();
    assert!(state.confirm().is_none());
    assert!(state.error().is_some());
}

#[test]
fn export_empty_basename_rejected() {
    let dir = scratch("export-basename");
    let mut state = io_dialogs::ExportDialogState::new();
    state.set_target_dir(dir.to_string_lossy().as_ref());
    let doc = Document::new();
    assert!(
        state
            .to_export_request(&doc, "  ", Some(NodeId::new(1)))
            .is_err()
    );
    cleanup(&dir);
}

#[test]
fn export_surface_lists_and_option_setters() {
    let mut state = io_dialogs::ExportDialogState::new();
    assert_eq!(state.formats().len(), 3);
    assert_eq!(state.scopes().len(), 3);
    state.set_single_file(true);
    state.set_include_node_name(false);
    assert!(state.single_file());
    assert!(!state.include_node_name());
}

#[test]
fn export_view_constructs_and_exposes_state() {
    let state = io_dialogs::ExportDialogState::new();
    let mut view =
        io_dialogs::ExportDialog::new("Export", state, theme::ShellColors::default(), i18n());
    assert!(view.state().is_open());
    view.set_on_outcome(Arc::new(|_outcome, _window| {}));
}

// ---------------------------------------------------------------------------
// Print page setup
// ---------------------------------------------------------------------------

#[test]
fn print_setup_default_a4_portrait_full_scale() {
    let state = io_dialogs::PrintPageSetupState::new();
    assert_eq!(state.paper(), io_dialogs::PaperSize::A4);
    assert_eq!(state.paper().dims_mm(), (210.0, 297.0));
    assert_eq!(state.orientation(), io_dialogs::Orientation::Portrait);
    assert_eq!(state.scale_percent(), 100);
    let setup = state.to_print_setup();
    assert_eq!(setup.paper, io_dialogs::PaperSize::A4);
}

#[test]
fn print_setup_out_of_range_margins_rejected() {
    let mut state = io_dialogs::PrintPageSetupState::new();
    state.set_margins(io_dialogs::PageMargins::new(120.0, 20.0, 20.0, 20.0));
    assert!(state.confirm().is_none());
    assert!(state.error().is_some());
}

#[test]
fn print_setup_out_of_range_scale_rejected() {
    let mut state = io_dialogs::PrintPageSetupState::new();
    state.set_scale(5);
    assert!(state.confirm().is_none());
    assert!(state.error().is_some());
}

#[test]
fn print_setup_landscape_collects_setup() {
    let mut state = io_dialogs::PrintPageSetupState::new();
    state.set_orientation(io_dialogs::Orientation::Landscape);
    state.select_paper(2); // Letter
    let setup = state.confirm().expect("setup confirmed");
    assert_eq!(setup.orientation, io_dialogs::Orientation::Landscape);
    assert_eq!(setup.paper, io_dialogs::PaperSize::Letter);
}

#[test]
fn orientation_lists_both_variants() {
    assert_eq!(io_dialogs::Orientation::all().len(), 2);
    assert_eq!(io_dialogs::PaperSize::all().len(), 3);
}

#[test]
fn print_setup_view_constructs_and_exposes_state() {
    let state = io_dialogs::PrintPageSetupState::new();
    let mut view = io_dialogs::PrintPageSetupDialog::new(
        "Page Setup",
        state,
        theme::ShellColors::default(),
        i18n(),
    );
    assert!(view.state().is_open());
    view.set_on_outcome(Arc::new(|_outcome, _window| {}));
}

// ---------------------------------------------------------------------------
// Backup dialog
// ---------------------------------------------------------------------------

#[test]
fn backup_now_action_carries_policy() {
    let policy = BackupPolicy::with_keep(3, None);
    let mut state = io_dialogs::BackupDialogState::new(policy);
    let result = state.backup_now();
    match result.action {
        io_dialogs::BackupAction::BackupNow => {}
        other => panic!("expected BackupNow, got {other:?}"),
    }
    assert_eq!(result.policy.keep, 3);
}

#[test]
fn restore_empty_path_rejected() {
    let policy = BackupPolicy::disabled();
    let mut state = io_dialogs::BackupDialogState::new(policy);
    assert!(state.request_restore().is_none());
    assert!(state.error().is_some());
    assert!(state.is_open());
}

#[test]
fn restore_requires_two_step_overwrite_approval() {
    let dir = scratch("backup-restore");
    let slot = dir.join(".note.ctd~");
    fs::write(&slot, b"backup bytes").expect("write slot");

    let policy = BackupPolicy::with_keep(3, None);
    let mut state = io_dialogs::BackupDialogState::new(policy);
    state.set_restore_path(slot.to_string_lossy().as_ref());

    assert!(state.request_restore().is_none());
    assert!(state.error().unwrap().contains("confirm"));

    state.approve_restore();
    assert!(state.restore_approved());
    let result = state.request_restore().expect("restore confirmed");
    match result.action {
        io_dialogs::BackupAction::Restore(path) => assert_eq!(path, slot),
        other => panic!("expected Restore, got {other:?}"),
    }
    cleanup(&dir);
}

#[test]
fn backup_close_action() {
    let mut state = io_dialogs::BackupDialogState::new(BackupPolicy::disabled());
    let result = state.close();
    assert_eq!(result.action, io_dialogs::BackupAction::Close);
}

#[test]
fn backup_view_constructs_and_exposes_state() {
    let state = io_dialogs::BackupDialogState::new(BackupPolicy::with_keep(3, None));
    let mut view =
        io_dialogs::BackupDialog::new("Backup", state, theme::ShellColors::default(), i18n());
    assert!(view.state().is_open());
    view.set_on_outcome(Arc::new(|_outcome, _window| {}));
}

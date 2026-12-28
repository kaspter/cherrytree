//! T6.2 controller smoke matrix (spec §6, E-01..E-12): headless import -> export
//! loop over a temporary directory, with every negative error path asserted.
//!
//! No GUI, no network, no oracle binary. Fixtures are read-only under
//! `ct-testkit/fixtures`; this test never copies or modifies them.

#![forbid(unsafe_code)]

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use ct_core::NodeId;
use ct_export::html::HtmlExportOptions;
use ct_export::pdf::PdfExportOptions;
use ct_export::txt::TxtExportOptions;
use ct_import::ImportFormat;
use ct_ui::import_export::{
    ExportCommand, ExportControllerError, ExportFormat, ExportOutcome, ExportRequest, ExportScope,
    ImportCommand, ImportControllerError, ImportParent, ImportRequest, map_export_command,
    map_import_command, run_export, run_import,
};

static COUNTER: AtomicU64 = AtomicU64::new(0);

/// Resolve a read-only shared fixture path.
fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("ct-testkit")
        .join("fixtures")
        .join(name)
}

/// Create a uniquely named scratch directory under the system temp dir.
///
/// The crate does not declare `tempfile` as a dev-dependency (Cargo.toml is
/// frozen for T6.2), so the system temp dir plus pid/nanos/counter is used;
/// each test removes its own directory on the way out.
fn scratch(label: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let counter = COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!(
        "ct-t62-{}-{}-{}-{}",
        label,
        std::process::id(),
        nanos,
        counter
    ));
    std::fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

/// Best-effort cleanup for a scratch directory.
fn cleanup(dir: &PathBuf) {
    let _ = std::fs::remove_dir_all(dir);
}

/// First child node of the implicit root, for body assertions.
fn first_child(doc: &ct_core::Document) -> NodeId {
    doc.tree
        .children_of(NodeId::ROOT)
        .expect("root children")
        .first()
        .copied()
        .expect("at least one node")
}

// ---------------------------------------------------------------------------
// Import: E-01 .. E-05
// ---------------------------------------------------------------------------

#[test]
fn e01_plain_text_file_imports() {
    let dir = scratch("import-txt");
    let source = dir.join("note.txt");
    std::fs::write(&source, "First line\nSecond line\nThird line\n").expect("write txt");

    let request = ImportRequest {
        format: ImportFormat::PlainText,
        source: source.clone(),
        parent: ImportParent::Root,
    };
    let outcome = run_import(&request).expect("txt import");

    assert!(
        outcome.node_count >= 1,
        "node_count: {}",
        outcome.node_count
    );
    assert!(
        !outcome.document.tree.node_ids().next().is_none(),
        "document holds nodes"
    );
    cleanup(&dir);
}

#[test]
fn e02_markdown_file_imports() {
    let dir = scratch("import-md");
    let source = dir.join("t62-note.md");
    std::fs::write(&source, "# Hello World\n\nThis is **bold** text.\n").expect("write md");

    let request = ImportRequest {
        format: ImportFormat::Markdown,
        source: source.clone(),
        parent: ImportParent::Root,
    };
    let outcome = run_import(&request).expect("md import");

    assert_eq!(outcome.format, ImportFormat::Markdown);
    assert_eq!(outcome.node_count, 1);
    let id = first_child(&outcome.document);
    let entry = outcome.document.node(id).expect("node entry");
    assert_eq!(entry.data.name, "t62-note");
    let body = entry.content.plain_text();
    assert!(body.contains("Hello World"), "body: {body:?}");
    assert!(body.contains("bold"), "body: {body:?}");
    cleanup(&dir);
}

#[test]
fn e03_keepnote_directory_imports() {
    let source = fixture("KeepNote");
    let request = ImportRequest {
        format: ImportFormat::KeepNote,
        source,
        parent: ImportParent::Root,
    };
    let outcome = run_import(&request).expect("keepnote import");
    assert_eq!(outcome.node_count, 5);
}

#[test]
fn e04_unknown_extension_maps_to_import_error() {
    let dir = scratch("import-unknown-ext");
    let source = dir.join("note.xyz");
    std::fs::write(&source, "body\n").expect("write");

    let request = ImportRequest {
        format: ImportFormat::Auto,
        source,
        parent: ImportParent::Root,
    };
    let error = run_import(&request).expect_err("unknown extension must fail");
    assert!(matches!(error, ImportControllerError::Import { .. }));
    cleanup(&dir);
}

#[test]
fn e05_missing_source_maps_to_import_error() {
    let source = std::env::temp_dir().join(format!(
        "ct-t62-missing-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::SeqCst)
    ));
    let request = ImportRequest {
        format: ImportFormat::PlainText,
        source: source.clone(),
        parent: ImportParent::Root,
    };
    let error = run_import(&request).expect_err("missing source must fail");
    match error {
        ImportControllerError::Import {
            source: path,
            message,
        } => {
            assert_eq!(path, source);
            assert!(!message.is_empty());
        }
    }
}

// ---------------------------------------------------------------------------
// Export: E-06 .. E-10
// ---------------------------------------------------------------------------

/// Import the E-01 plain-text document once, reused by the export cases.
fn imported_document() -> ct_core::Document {
    let dir = scratch("import-loop");
    let source = dir.join("loop.txt");
    std::fs::write(
        &source,
        "Loop node body line one\nLoop node body line two\n",
    )
    .expect("write");
    let request = ImportRequest {
        format: ImportFormat::PlainText,
        source,
        parent: ImportParent::Root,
    };
    let outcome = run_import(&request).expect("loop import");
    cleanup(&dir);
    outcome.document
}

#[test]
fn e06_txt_whole_tree_export_writes_files() {
    let document = imported_document();
    let out = scratch("export-txt");
    let request = ExportRequest {
        format: ExportFormat::Txt,
        scope: ExportScope::AllTree,
        document: &document,
        document_basename: "loop.txt".to_owned(),
        target_dir: out.clone(),
        selected: None,
        txt_options: TxtExportOptions::default(),
        html_options: HtmlExportOptions::default(),
        pdf_options: PdfExportOptions::default(),
    };
    let report = match run_export(&request).expect("txt export") {
        ExportOutcome::Txt(report) => report,
        other => panic!("expected Txt outcome, got {other:?}"),
    };

    assert!(!report.files.is_empty(), "txt report lists files");
    assert!(
        report.bytes_written > 0,
        "bytes_written: {}",
        report.bytes_written
    );
    for file in &report.files {
        let on_disk = report.root_dir.join(file);
        assert!(on_disk.exists(), "expected file on disk: {on_disk:?}");
        assert!(on_disk.metadata().expect("metadata").len() > 0);
    }
    cleanup(&out);
}

#[test]
fn e07_html_whole_tree_export_writes_assets() {
    let document = imported_document();
    let out = scratch("export-html");
    let request = ExportRequest {
        format: ExportFormat::Html,
        scope: ExportScope::AllTree,
        document: &document,
        document_basename: "loop.txt".to_owned(),
        target_dir: out.clone(),
        selected: None,
        txt_options: TxtExportOptions::default(),
        html_options: HtmlExportOptions::default(),
        pdf_options: PdfExportOptions::default(),
    };
    let report = match run_export(&request).expect("html export") {
        ExportOutcome::Html(report) => report,
        other => panic!("expected Html outcome, got {other:?}"),
    };

    assert!(!report.files.is_empty(), "html report lists files");
    assert!(
        report.files.iter().any(|f| f.rel_path.starts_with("res/")),
        "static resources under res/: {:?}",
        report.files
    );
    cleanup(&out);
}

#[test]
fn e08_pdf_whole_tree_export_writes_document() {
    let document = imported_document();
    let out = scratch("export-pdf");
    let request = ExportRequest {
        format: ExportFormat::Pdf,
        scope: ExportScope::AllTree,
        document: &document,
        document_basename: "loop.txt".to_owned(),
        target_dir: out.clone(),
        selected: None,
        txt_options: TxtExportOptions::default(),
        html_options: HtmlExportOptions::default(),
        pdf_options: PdfExportOptions::default(),
    };
    let report = match run_export(&request).expect("pdf export") {
        ExportOutcome::Pdf(report) => report,
        other => panic!("expected Pdf outcome, got {other:?}"),
    };

    assert!(report.size > 0, "pdf size: {}", report.size);
    assert!(report.pages >= 1, "pdf pages: {}", report.pages);
    cleanup(&out);
}

#[test]
fn e09_node_scope_without_selection_is_missing_selection() {
    let document = imported_document();
    let out = scratch("export-missing-selection");

    for scope in [ExportScope::CurrentNode, ExportScope::NodeAndSubnodes] {
        let request = ExportRequest {
            format: ExportFormat::Txt,
            scope,
            document: &document,
            document_basename: "loop.txt".to_owned(),
            target_dir: out.clone(),
            selected: None,
            txt_options: TxtExportOptions::default(),
            html_options: HtmlExportOptions::default(),
            pdf_options: PdfExportOptions::default(),
        };
        let error = run_export(&request).expect_err("missing selection must fail");
        assert!(
            matches!(error, ExportControllerError::MissingSelection),
            "scope {scope:?}: {error:?}"
        );
    }
    cleanup(&out);
}

#[test]
fn e10_unwritable_target_maps_to_export_error() {
    let document = imported_document();
    // /proc is read-only; a directory created underneath cannot be written.
    let out = PathBuf::from("/proc").join(format!(
        "ct-t62-nope-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::SeqCst)
    ));
    let request = ExportRequest {
        format: ExportFormat::Txt,
        scope: ExportScope::AllTree,
        document: &document,
        document_basename: "loop.txt".to_owned(),
        target_dir: out,
        selected: None,
        txt_options: TxtExportOptions::default(),
        html_options: HtmlExportOptions::default(),
        pdf_options: PdfExportOptions::default(),
    };
    let error = run_export(&request).expect_err("unwritable target must fail");
    assert!(matches!(error, ExportControllerError::Export { .. }));
}

// ---------------------------------------------------------------------------
// Command mapping: E-11
// ---------------------------------------------------------------------------

#[test]
fn e11_command_ids_map_per_spec_table() {
    let import_cases = [
        ("import_html_file", ImportFormat::Html, false),
        ("import_txt_file", ImportFormat::PlainText, false),
        ("import_md_file", ImportFormat::Markdown, false),
        ("import_tomboy", ImportFormat::Tomboy, false),
        ("import_gnote", ImportFormat::Tomboy, false),
        ("import_zim", ImportFormat::Zim, true),
        ("import_keepnote", ImportFormat::KeepNote, true),
        ("import_mempad", ImportFormat::Mempad, false),
        ("import_indented_list", ImportFormat::IndentedList, false),
        ("import_treepad", ImportFormat::Treepad, false),
        ("import_leo", ImportFormat::Leo, false),
        ("import_rednotebook", ImportFormat::RedNotebook, false),
        ("import_notecase", ImportFormat::NoteCase, false),
    ];
    for (id, format, is_dir) in import_cases {
        assert_eq!(
            map_import_command(id),
            Some(ImportCommand { format, is_dir }),
            "import mapping for {id}"
        );
    }

    // Deferred CherryTree mounts and unknown ids do not map to the v1 controller.
    for id in ["import_ct_file", "import_ct_folder", "not_a_command"] {
        assert!(
            map_import_command(id).is_none(),
            "expected no mapping for {id}"
        );
    }

    let export_cases = [
        ("export_txt", ExportFormat::Txt),
        ("export_html", ExportFormat::Html),
        ("export_pdf", ExportFormat::Pdf),
    ];
    for (id, format) in export_cases {
        assert_eq!(
            map_export_command(id),
            Some(ExportCommand { format }),
            "export mapping for {id}"
        );
    }
    for id in ["export_ct", "not_a_command"] {
        assert!(
            map_export_command(id).is_none(),
            "expected no mapping for {id}"
        );
    }
}

// ---------------------------------------------------------------------------
// Option pass-through: E-12
// ---------------------------------------------------------------------------

#[test]
fn e12_single_file_option_propagates() {
    let document = imported_document();

    // TXT single-file: a single concatenated .txt is produced.
    let txt_out = scratch("export-txt-single");
    let txt_options = TxtExportOptions {
        single_file: true,
        ..Default::default()
    };
    let txt_request = ExportRequest {
        format: ExportFormat::Txt,
        scope: ExportScope::AllTree,
        document: &document,
        document_basename: "loop.txt".to_owned(),
        target_dir: txt_out.clone(),
        selected: None,
        txt_options,
        html_options: HtmlExportOptions::default(),
        pdf_options: PdfExportOptions::default(),
    };
    let txt_report = match run_export(&txt_request).expect("txt single export") {
        ExportOutcome::Txt(report) => report,
        other => panic!("expected Txt outcome, got {other:?}"),
    };
    assert_eq!(
        txt_report.files.len(),
        1,
        "txt single-file produces one file"
    );
    assert!(txt_report.files[0].extension().is_some_and(|e| e == "txt"));
    cleanup(&txt_out);

    // HTML single-file: the single_file flag is forwarded; one html page is written.
    let html_out = scratch("export-html-single");
    let html_options = HtmlExportOptions {
        single_file: true,
        ..Default::default()
    };
    let html_request = ExportRequest {
        format: ExportFormat::Html,
        scope: ExportScope::AllTree,
        document: &document,
        document_basename: "loop.txt".to_owned(),
        target_dir: html_out.clone(),
        selected: None,
        txt_options: TxtExportOptions::default(),
        html_options,
        pdf_options: PdfExportOptions::default(),
    };
    let html_report = match run_export(&html_request).expect("html single export") {
        ExportOutcome::Html(report) => report,
        other => panic!("expected Html outcome, got {other:?}"),
    };
    assert!(
        html_report
            .files
            .iter()
            .any(|f| f.rel_path.ends_with(".html")),
        "html single file: {:?}",
        html_report.files
    );
    cleanup(&html_out);
}

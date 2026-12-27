//! Unit and fixture-level tests for the txt exporter (spec T3.2).
//!
//! Synthetic documents cover layout, naming, deduplication, sanitization and
//! edge cases; frozen fixtures are loaded read-only and exported into
//! `tempfile` directories. The oracle byte-comparison gate runs only when an
//! oracle binary is available (`CT_ORACLE_BIN` or `out/oracle-src/build/cherrytree`).

use std::path::PathBuf;

use ct_core::{Document, NodeContent, NodeData, NodeId};
use tempfile::tempdir;

use super::{TxtExportError, TxtExportOptions, export_txt_dir, export_txt_document};

fn fixtures_dir() -> PathBuf {
    let manifest = std::env::var("CARGO_MANIFEST_DIR").expect("manifest dir");
    PathBuf::from(manifest).join("../ct-testkit/fixtures")
}

fn add_node(doc: &mut Document, parent: NodeId, name: &str, text: &str) -> NodeId {
    doc.create_node(
        parent,
        NodeData::new(name),
        NodeContent::from_plain_text(text),
    )
    .expect("create node")
}

#[test]
fn single_file_concatenates_preorder_with_headings() {
    let mut doc = Document::new();
    let a = add_node(&mut doc, NodeId::ROOT, "a", "alpha");
    let _b = add_node(&mut doc, NodeId::ROOT, "b", "beta");
    let _c = add_node(&mut doc, a, "c", "gamma");

    let tmp = tempdir().expect("temp dir");
    let opts = TxtExportOptions {
        single_file: true,
        ..Default::default()
    };
    let report = export_txt_document(&doc, tmp.path(), &opts).expect("export");
    assert_eq!(report.node_count, 3);

    let text = std::fs::read_to_string(tmp.path().join(&report.files[0])).expect("read file");
    assert_eq!(text, "# a\nalpha\n\n## c\ngamma\n\n# b\nbeta\n\n");
}

#[test]
fn flat_filenames_carry_hierarchy_and_id() {
    let mut doc = Document::new();
    let b = add_node(&mut doc, NodeId::ROOT, "b", "x");
    let _c = add_node(&mut doc, b, "c", "y");

    let tmp = tempdir().expect("temp dir");
    let report =
        export_txt_document(&doc, tmp.path(), &TxtExportOptions::default()).expect("export");
    assert_eq!(report.files.len(), 2);
    assert!(report.files.iter().any(|f| f.as_os_str() == "b_1.txt"));
    assert!(report.files.iter().any(|f| f.as_os_str() == "b--c_2.txt"));
}

#[test]
fn subfolder_empty_parent_is_folder_only_unless_include_empty_parents() {
    let mut doc = Document::new();
    let parent = add_node(&mut doc, NodeId::ROOT, "parent", "");
    let _child = add_node(&mut doc, parent, "child", "kid");

    let tmp = tempdir().expect("temp dir");
    let opts = TxtExportOptions {
        subfolders: true,
        ..Default::default()
    };
    let report = export_txt_document(&doc, tmp.path(), &opts).expect("export");
    assert_eq!(report.files.len(), 1);
    assert!(report.files[0].starts_with("parent_1/"));

    let tmp2 = tempdir().expect("temp dir");
    let opts2 = TxtExportOptions {
        subfolders: true,
        include_empty_parents: true,
        ..Default::default()
    };
    let report2 = export_txt_document(&doc, tmp2.path(), &opts2).expect("export");
    assert_eq!(report2.files.len(), 2);
}

#[test]
fn duplicate_flat_stems_get_suffix_when_id_excluded() {
    let mut doc = Document::new();
    let _a = add_node(&mut doc, NodeId::ROOT, "dup", "1");
    let _b = add_node(&mut doc, NodeId::ROOT, "dup", "2");

    let tmp = tempdir().expect("temp dir");
    let opts = TxtExportOptions {
        exclude_node_id: true,
        ..Default::default()
    };
    let report = export_txt_document(&doc, tmp.path(), &opts).expect("export");
    let names: Vec<String> = report
        .files
        .iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect();
    assert!(names.contains(&"dup.txt".to_owned()));
    assert!(names.contains(&"dup (1).txt".to_owned()));
}

#[test]
fn malicious_node_name_is_sanitized_without_path_traversal() {
    let mut doc = Document::new();
    let _a = add_node(&mut doc, NodeId::ROOT, "..//evil:name?", "x");

    let tmp = tempdir().expect("temp dir");
    let report =
        export_txt_document(&doc, tmp.path(), &TxtExportOptions::default()).expect("export");
    for file in &report.files {
        assert!(
            !file
                .components()
                .any(|component| component.as_os_str() == "..")
        );
    }
}

#[test]
fn unsupported_format_and_missing_password_are_rejected() {
    let tmp = tempdir().expect("temp dir");
    let other = tmp.path().join("note.txt");
    std::fs::write(&other, "hello").expect("write file");

    let opts = TxtExportOptions::default();
    let err = export_txt_dir(&other, tmp.path(), &opts, None).expect_err("unsupported");
    assert!(matches!(err, TxtExportError::UnsupportedFormat(_)));

    let ctx = fixtures_dir().join("test_документ.ctx");
    let err = export_txt_dir(&ctx, tmp.path(), &opts, None).expect_err("missing password");
    assert!(matches!(err, TxtExportError::InvalidOption(_)));
}

#[test]
fn empty_document_exports_without_panic() {
    let doc = Document::new();
    let tmp = tempdir().expect("temp dir");
    let opts = TxtExportOptions {
        single_file: true,
        ..Default::default()
    };
    let report = export_txt_document(&doc, tmp.path(), &opts).expect("export");
    assert_eq!(report.node_count, 0);
    assert_eq!(report.files.len(), 1);
}

fn compare_single_file(rel: &str, password: Option<&str>) {
    let source = fixtures_dir().join(rel);
    let tmp = tempdir().expect("temp dir");
    let opts = TxtExportOptions {
        single_file: true,
        ..Default::default()
    };
    let report = export_txt_dir(&source, tmp.path(), &opts, password).expect("export");
    let actual = std::fs::read(tmp.path().join(&report.files[0])).expect("read export");
    let expected = std::fs::read(fixtures_dir().join("test.export.txt")).expect("read reference");
    assert_eq!(actual, expected, "{rel} single file must be byte-exact");
}

#[test]
fn ctb_single_file_matches_reference_bytes() {
    compare_single_file("test_документ.ctb", None);
}

#[test]
fn ctd_single_file_matches_reference_bytes() {
    compare_single_file("test_документ.ctd", None);
}

#[test]
fn ctx_single_file_matches_reference_bytes() {
    compare_single_file("test_документ.ctx", Some("7zr"));
}

#[test]
fn ctz_single_file_matches_reference_bytes() {
    compare_single_file("test_документ.ctz", Some("7zr"));
}

#[test]
fn multifile_single_file_matches_reference_bytes() {
    compare_single_file("test_папка", None);
}

#[test]
fn directory_export_matches_layout() {
    let source = fixtures_dir().join("test_документ.ctb");
    let tmp = tempdir().expect("temp dir");
    let report =
        export_txt_dir(&source, tmp.path(), &TxtExportOptions::default(), None).expect("export");
    assert_eq!(report.node_count, 10);
    assert_eq!(report.files.len(), 10);
    assert!(report.root_dir.ends_with("test_документ.ctb_TXT"));
}

#[test]
fn other_fixtures_export_without_error() {
    let cases: [(&str, Option<&str>, usize); 4] = [
        ("MULTI_NODE_TEST_FIXTURE.ctd", None, 46),
        ("7zr.ctz", Some("7zr"), 1),
        ("mimetype_ctb.ctb", None, 5),
        ("SourCherry", None, 1),
    ];
    for (rel, password, expected) in cases {
        let source = fixtures_dir().join(rel);
        let tmp = tempdir().expect("temp dir");
        let report =
            export_txt_dir(&source, tmp.path(), &TxtExportOptions::default(), password).expect(rel);
        assert_eq!(report.node_count, expected, "{rel} node count");
        assert_eq!(report.files.len(), expected, "{rel} file count");
    }
}

#[test]
fn sourcherry_falls_back_to_parsing_error_text() {
    let source = fixtures_dir().join("SourCherry");
    let tmp = tempdir().expect("temp dir");
    let opts = TxtExportOptions {
        single_file: true,
        ..Default::default()
    };
    let report = export_txt_dir(&source, tmp.path(), &opts, None).expect("export");
    let text = std::fs::read_to_string(tmp.path().join(&report.files[0])).expect("read export");
    assert!(text.contains("PARSING ERROR"));
}

#[test]
fn sevenzr_node_content_is_exported() {
    let source = fixtures_dir().join("7zr.ctz");
    let tmp = tempdir().expect("temp dir");
    let opts = TxtExportOptions {
        single_file: true,
        ..Default::default()
    };
    let report = export_txt_dir(&source, tmp.path(), &opts, Some("7zr")).expect("export");
    let text = std::fs::read_to_string(tmp.path().join(&report.files[0])).expect("read export");
    assert!(text.contains("NodeName"));
    assert!(text.contains("NodeContent"));
}

#[test]
fn oracle_byte_comparison_when_available() {
    let bin = std::env::var("CT_ORACLE_BIN").unwrap_or_else(|_| {
        let manifest = std::env::var("CARGO_MANIFEST_DIR").expect("manifest dir");
        PathBuf::from(manifest)
            .join("../../out/oracle-src/build/cherrytree")
            .to_string_lossy()
            .into_owned()
    });
    let executable = std::fs::metadata(&bin)
        .map(|metadata| {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                metadata.permissions().mode() & 0o111 != 0
            }
            #[cfg(not(unix))]
            {
                true
            }
        })
        .unwrap_or(false);
    if !executable {
        eprintln!("oracle binary unavailable; skipping oracle byte comparison");
        return;
    }

    let fixture = fixtures_dir().join("test_документ.ctb");
    let oracle_dir = tempdir().expect("oracle output dir");
    let status = std::process::Command::new(&bin)
        .arg("--export_to_txt_dir")
        .arg(oracle_dir.path())
        .arg("--export_single_file")
        .arg(&fixture)
        .status()
        .expect("run oracle");
    assert!(status.success(), "oracle export exited unsuccessfully");

    let oracle_file = oracle_dir.path().join("test_документ.ctb.txt");
    let oracle_bytes = std::fs::read(&oracle_file).expect("read oracle output");

    let our_dir = tempdir().expect("our output dir");
    let opts = TxtExportOptions {
        single_file: true,
        ..Default::default()
    };
    let report = export_txt_dir(&fixture, our_dir.path(), &opts, None).expect("export");
    let our_bytes = std::fs::read(our_dir.path().join(&report.files[0])).expect("read our export");

    assert_eq!(our_bytes, oracle_bytes, "oracle byte comparison");
}

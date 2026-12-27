//! Dispatcher / Auto-detection and type-mismatch tests.
#![forbid(unsafe_code)]

mod common;

use std::path::Path;

use ct_import::{ImportError, ImportFormat, detect_format, import_path, import_zim};

#[test]
fn auto_detects_by_extension() {
    let result = import_path(&common::fixture("mimetype_html.html"), None).expect("import");
    assert_eq!(result.format, ImportFormat::Html);

    let result = import_path(&common::fixture("md_testfile.md"), None).expect("import");
    assert_eq!(result.format, ImportFormat::Markdown);

    let result = import_path(&common::fixture("mempad_test.lst"), None).expect("import");
    assert_eq!(result.format, ImportFormat::Mempad);
}

#[test]
fn auto_detects_remaining_extensions() {
    assert_eq!(
        detect_format(Path::new("notes.note")),
        Some(ImportFormat::Tomboy)
    );
    assert_eq!(
        detect_format(Path::new("outline.hjt")),
        Some(ImportFormat::Treepad)
    );
    assert_eq!(
        detect_format(Path::new("tree.leo")),
        Some(ImportFormat::Leo)
    );
    assert_eq!(
        detect_format(Path::new("plain.txt")),
        Some(ImportFormat::PlainText)
    );
}

#[test]
fn unknown_extension_is_unsupported() {
    let mut file = tempfile::NamedTempFile::with_suffix(".xml").expect("temp");
    use std::io::Write;
    file.write_all(b"<x/>").expect("write");
    let err = import_path(file.path(), Some(ImportFormat::Auto)).expect_err("must fail");
    assert!(matches!(err, ImportError::UnsupportedFormat { .. }));
}

#[test]
fn directory_rejected_for_file_importer() {
    let err = import_path(&common::fixture("ZimWiki"), Some(ImportFormat::PlainText))
        .expect_err("must fail");
    assert!(matches!(err, ImportError::UnsupportedFormat { .. }));
}

#[test]
fn symlink_in_notebook_dir_is_skipped() {
    let real = tempfile::tempdir().expect("real");
    std::fs::write(
        real.path().join("inside.txt"),
        "Creation-Date: 2020-01-01\n\nbody\n",
    )
    .expect("write");
    let root = tempfile::tempdir().expect("root");
    std::os::unix::fs::symlink(real.path(), root.path().join("link")).expect("symlink");
    let result = import_zim(root.path()).expect("import");
    assert!(
        result.warnings.iter().any(|w| w.kind == "symlink_skipped"),
        "missing symlink_skipped warning: {:?}",
        result.warnings
    );
}

#[test]
fn file_rejected_for_directory_importer() {
    let err = import_path(
        &common::fixture("mimetype_html.html"),
        Some(ImportFormat::Zim),
    )
    .expect_err("must fail");
    assert!(matches!(err, ImportError::UnsupportedFormat { .. }));
}

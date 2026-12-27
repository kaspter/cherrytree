//! Dispatcher / Auto-detection and type-mismatch tests.
#![forbid(unsafe_code)]

mod common;

use ct_import::{ImportError, ImportFormat, import_path};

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
fn file_rejected_for_directory_importer() {
    let err = import_path(
        &common::fixture("mimetype_html.html"),
        Some(ImportFormat::Zim),
    )
    .expect_err("must fail");
    assert!(matches!(err, ImportError::UnsupportedFormat { .. }));
}

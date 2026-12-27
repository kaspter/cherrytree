//! T3.5 importers for legacy CherryTree note formats.
//!
//! The crate implements the twelve importers listed in `docs/rust/spec/importers.md`:
//! HTML, plain text, Markdown, Tomboy, ZimWiki, KeepNote, Mempad, IndentedList,
//! Treepad, Leo, RedNotebook and NoteCase. Parsers produce in-memory [`RawNode`]
//! trees; [`assemble`] attaches them to a fresh [`ct_core::Document`] and resolves
//! internal links.
//!
//! - No `unsafe` code; the crate stays free of new third-party parsing crates.
//! - All importers are UTF-8 only; legacy encodings are reported, not transcoded.
//! - Binary/structural failures are [`ImportError`]; degraded/dropped resources are
//!   [`ImportWarning`].

#![forbid(unsafe_code)]

mod common;
mod error;
mod html;
mod indented_list;
mod keepnote;
mod leo;
mod markdown;
mod mempad;
mod notecase;
mod rednotebook;
mod text;
mod tomboy;
mod treepad;
mod zim;

use std::path::{Path, PathBuf};

pub use common::{
    HRULE, RawNode, Syntax, TABLE_CELLS_GO_LIGHT, TABLE_COL_WIDTH, assemble, codebox_anchor,
    local_image_path_safe, normalize_link, read_bytes, read_utf8,
};
pub use error::{ImportError, ImportWarning};

use ct_core::Document;

/// The twelve supported source formats plus auto-detection (spec §2.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ImportFormat {
    /// HTML / XHTML fragment.
    Html,
    /// Plain text.
    PlainText,
    /// Markdown.
    Markdown,
    /// Tomboy/Gnote note XML.
    Tomboy,
    /// ZimWiki notebook directory.
    Zim,
    /// KeepNote notebook directory.
    KeepNote,
    /// Mempad binary `.lst`.
    Mempad,
    /// Indented plain-text outline.
    IndentedList,
    /// Treepad outline text.
    Treepad,
    /// Leo outline XML.
    Leo,
    /// RedNotebook HTML export.
    RedNotebook,
    /// NoteCase HTML export.
    NoteCase,
    /// Detect the format from the extension; directories are not auto-detected.
    Auto,
}

/// Result of a successful import: the assembled document, node count and warnings.
#[derive(Debug)]
pub struct ImportResult {
    /// Assembled document (no storage kind, implicit root).
    pub document: Document,
    /// The effective format used (after `Auto` detection).
    pub format: ImportFormat,
    /// Original input path, preserved verbatim as passed in.
    pub source: PathBuf,
    /// Real node count (excluding the implicit root and virtual wrapper roots).
    pub node_count: usize,
    /// Non-fatal diagnostics collected during import.
    pub warnings: Vec<ImportWarning>,
}

/// Auto-detect a format from the path extension (spec §2.2).
///
/// Directories are never auto-detected; `Zim`/`KeepNote`/`RedNotebook`/`NoteCase`
/// must be requested explicitly.
pub fn detect_format(path: &Path) -> Option<ImportFormat> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_lowercase())?;
    match ext.as_str() {
        "html" | "htm" => Some(ImportFormat::Html),
        "md" => Some(ImportFormat::Markdown),
        "lst" => Some(ImportFormat::Mempad),
        "hjt" => Some(ImportFormat::Treepad),
        "leo" => Some(ImportFormat::Leo),
        "note" => Some(ImportFormat::Tomboy),
        "txt" => Some(ImportFormat::PlainText),
        _ => None,
    }
}

/// Unified entry: `format = None` behaves like [`ImportFormat::Auto`] (spec §2.3).
pub fn import_path(path: &Path, format: Option<ImportFormat>) -> Result<ImportResult, ImportError> {
    let requested = format.unwrap_or(ImportFormat::Auto);
    let effective = match requested {
        ImportFormat::Auto => detect_format(path).ok_or_else(|| {
            ImportError::unsupported(path, "file extension does not match any supported importer")
        })?,
        other => other,
    };
    check_type(path, effective)?;

    let mut warnings: Vec<ImportWarning> = Vec::new();
    let roots = load_roots(path, effective, &mut warnings)?;
    let (document, node_count, more_warnings) = assemble(roots)?;
    warnings.extend(more_warnings);

    Ok(ImportResult {
        document,
        format: effective,
        source: path.to_path_buf(),
        node_count,
        warnings,
    })
}

/// Directory-only formats.
fn is_directory_format(format: ImportFormat) -> bool {
    matches!(format, ImportFormat::Zim | ImportFormat::KeepNote)
}

/// Reject a directory fed to a file importer, or a file fed to a directory importer.
fn check_type(path: &Path, format: ImportFormat) -> Result<(), ImportError> {
    if is_directory_format(format) {
        if !path.is_dir() {
            return Err(ImportError::unsupported(
                path,
                "this importer expects a notebook directory",
            ));
        }
    } else if path.is_dir() {
        return Err(ImportError::unsupported(
            path,
            "this importer expects a single file",
        ));
    }
    Ok(())
}

fn load_roots(
    path: &Path,
    format: ImportFormat,
    warnings: &mut Vec<ImportWarning>,
) -> Result<Vec<common::RawNode>, ImportError> {
    let roots = match format {
        ImportFormat::Html => vec![html::import_html_file(path, warnings)?],
        ImportFormat::PlainText => vec![text::import_plain_text_file(path, warnings)?],
        ImportFormat::Markdown => vec![markdown::import_markdown_file(path, warnings)?],
        ImportFormat::Tomboy => tomboy::import_tomboy_file(path, warnings)?,
        ImportFormat::Zim => zim::import_zim_dir(path, warnings)?,
        ImportFormat::KeepNote => keepnote::import_keepnote_dir(path, warnings)?,
        ImportFormat::Mempad => mempad::import_mempad_file(path, warnings)?,
        ImportFormat::IndentedList => indented_list::import_file(path, warnings)?,
        ImportFormat::Treepad => treepad::import_file(path, warnings)?,
        ImportFormat::Leo => leo::import_leo_file(path, warnings)?,
        ImportFormat::RedNotebook => rednotebook::import_file(path, warnings)?,
        ImportFormat::NoteCase => notecase::import_file(path, warnings)?,
        ImportFormat::Auto => unreachable!("Auto is resolved before load_roots"),
    };
    Ok(roots)
}

/// Import an HTML file.
pub fn import_html(path: &Path) -> Result<ImportResult, ImportError> {
    import_path(path, Some(ImportFormat::Html))
}

/// Import a plain-text file.
pub fn import_plain_text(path: &Path) -> Result<ImportResult, ImportError> {
    import_path(path, Some(ImportFormat::PlainText))
}

/// Import a Markdown file.
pub fn import_markdown(path: &Path) -> Result<ImportResult, ImportError> {
    import_path(path, Some(ImportFormat::Markdown))
}

/// Import a Tomboy/Gnote note file.
pub fn import_tomboy(path: &Path) -> Result<ImportResult, ImportError> {
    import_path(path, Some(ImportFormat::Tomboy))
}

/// Import a ZimWiki notebook directory.
pub fn import_zim(path: &Path) -> Result<ImportResult, ImportError> {
    import_path(path, Some(ImportFormat::Zim))
}

/// Import a KeepNote notebook directory.
pub fn import_keepnote(path: &Path) -> Result<ImportResult, ImportError> {
    import_path(path, Some(ImportFormat::KeepNote))
}

/// Import a Mempad binary file.
pub fn import_mempad(path: &Path) -> Result<ImportResult, ImportError> {
    import_path(path, Some(ImportFormat::Mempad))
}

/// Import an indented plain-text outline.
pub fn import_indented_list(path: &Path) -> Result<ImportResult, ImportError> {
    import_path(path, Some(ImportFormat::IndentedList))
}

/// Import a Treepad outline file.
pub fn import_treepad(path: &Path) -> Result<ImportResult, ImportError> {
    import_path(path, Some(ImportFormat::Treepad))
}

/// Import a Leo outline file.
pub fn import_leo(path: &Path) -> Result<ImportResult, ImportError> {
    import_path(path, Some(ImportFormat::Leo))
}

/// Import a RedNotebook HTML export.
pub fn import_rednotebook(path: &Path) -> Result<ImportResult, ImportError> {
    import_path(path, Some(ImportFormat::RedNotebook))
}

/// Import a NoteCase HTML export.
pub fn import_notecase(path: &Path) -> Result<ImportResult, ImportError> {
    import_path(path, Some(ImportFormat::NoteCase))
}

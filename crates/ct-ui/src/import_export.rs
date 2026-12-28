//! Import / export controller for the ct-ui shell (spec T6.2,
//! `docs/rust/spec/import-export-dialogs.md` v1.0).
//!
//! This module is pure logic: it maps registry command ids to importer/exporter
//! formats, builds request/response values, and dispatches to the existing
//! `ct-import` / `ct-export` entry points. It never constructs a GPUI type,
//! spawns a process, touches the network, or pops a file/dialog selector.
//! Dialog composition, parent-node picking, encoding prompts and overwrite
//! confirmations are deferred to later wiring waves (spec §10 OBS-01..06).

use std::fmt::{self, Display};
use std::path::PathBuf;

use ct_core::NodeId;
use ct_export::export_txt_document;
use ct_export::html::HtmlExportOptions;
use ct_export::html::export_html_dir;
use ct_export::pdf::PdfExportOptions;
use ct_export::pdf::export_pdf;
use ct_export::txt::TxtExportOptions;
use ct_import::{ImportFormat, ImportWarning, import_path};

// ---------------------------------------------------------------------------
// Import: request / outcome / error
// ---------------------------------------------------------------------------

/// Import parent target (upstream `select_parent_dialog` branches; the modal
/// picker itself is deferred).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportParent {
    /// Attach to the document root.
    Root,
    /// Attach under the currently selected node (resolved by the wiring layer).
    SelectedNode(NodeId),
}

/// Import request: resolved format + source path + mount target.
#[derive(Debug, Clone)]
pub struct ImportRequest {
    /// Resolved importer format (never `Auto` from the command mapping).
    pub format: ImportFormat,
    /// Source file or directory path, supplied by the caller.
    pub source: PathBuf,
    /// Mount target; metadata only at this layer (OBS-02).
    pub parent: ImportParent,
}

/// Successful import result: assembled free-standing document plus lower-layer
/// warnings passed through verbatim.
#[derive(Debug, Clone)]
pub struct ImportOutcome {
    /// Assembled document (not attached to any live tree store yet; OBS-02).
    pub document: ct_core::Document,
    /// Effective importer format after dispatch.
    pub format: ImportFormat,
    /// Real node count (excluding the implicit root and virtual wrapper roots).
    pub node_count: usize,
    /// Non-fatal diagnostics collected by the importer.
    pub warnings: Vec<ImportWarning>,
}

/// Fatal import failure at the controller boundary.
///
/// Kept `Clone + Send + Sync + 'static`: the lower importer's `ImportError`
/// carries a non-clonable `io::Error`, so it is collapsed into a diagnostic
/// message here rather than forwarded as a source chain. The `Error` trait is
/// implemented by hand: `thiserror` treats a field named `source` as the error
/// source (which must itself implement `Error`), whereas the frozen contract
/// here carries a `PathBuf` diagnostic path instead.
#[derive(Debug, Clone)]
pub enum ImportControllerError {
    /// The importer reported a fatal failure (IO / unsupported format /
    /// invalid data / decode).
    Import {
        /// Source path that was being imported.
        source: PathBuf,
        /// Lower-layer error, rendered for diagnostics.
        message: String,
    },
}

impl Display for ImportControllerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Import { source, message } => {
                write!(f, "import failed for {source:?}: {message}")
            }
        }
    }
}

impl std::error::Error for ImportControllerError {}

impl From<ct_import::ImportError> for ImportControllerError {
    fn from(error: ct_import::ImportError) -> Self {
        let (source, message) = match &error {
            ct_import::ImportError::Io { path, .. }
            | ct_import::ImportError::UnsupportedFormat { path, .. }
            | ct_import::ImportError::InvalidData { path, .. }
            | ct_import::ImportError::Decode { path, .. } => (path.clone(), error.to_string()),
        };
        Self::Import { source, message }
    }
}

/// Dispatch an import request to `ct-import`.
///
/// The `parent` field is carried as metadata only; attaching the returned
/// document to the live tree store is out of scope (OBS-02). The controller
/// does not re-check the filesystem: lower-layer IO/type mismatches map
/// through the importer's own error path.
pub fn run_import(request: &ImportRequest) -> Result<ImportOutcome, ImportControllerError> {
    let result = import_path(&request.source, Some(request.format))?;
    Ok(ImportOutcome {
        document: result.document,
        format: result.format,
        node_count: result.node_count,
        warnings: result.warnings,
    })
}

// ---------------------------------------------------------------------------
// Export: request / outcome / error
// ---------------------------------------------------------------------------

/// Export format (v1: TXT / HTML / PDF; CherryTree "save as" is OBS-03).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportFormat {
    /// Plain text.
    Txt,
    /// HTML directory / single file.
    Html,
    /// PDF document.
    Pdf,
}

/// Export scope (v1 subset of upstream `CtExporting`; `SELECTED_TEXT` is
/// OBS-01).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportScope {
    /// Selected node itself only.
    CurrentNode,
    /// Selected node and all of its descendants.
    NodeAndSubnodes,
    /// Whole document tree.
    AllTree,
}

/// Export request: document + format + scope + target directory + option
/// pass-through.
#[derive(Debug, Clone)]
pub struct ExportRequest<'a> {
    /// Output format.
    pub format: ExportFormat,
    /// Output scope.
    pub scope: ExportScope,
    /// Document being exported, borrowed immutably.
    pub document: &'a ct_core::Document,
    /// Source file basename (with extension); passed through to HTML/PDF
    /// options and used for file-name derivation.
    pub document_basename: String,
    /// Target directory (directory holding the output file/directory).
    pub target_dir: PathBuf,
    /// Currently selected node id, resolved by the wiring layer; required
    /// only when the scope restricts the export to a selected node.
    pub selected: Option<NodeId>,
    /// TXT options.
    pub txt_options: TxtExportOptions,
    /// HTML options; `roots` / `include_subnodes` / `document_basename` are
    /// filled by the controller from the scope and request.
    pub html_options: HtmlExportOptions,
    /// PDF options; `roots` / `include_subnodes` / `document_basename` are
    /// filled by the controller from the scope and request.
    pub pdf_options: PdfExportOptions,
}

/// Unified export outcome, carrying the lower-layer report per format.
#[derive(Debug, Clone)]
pub enum ExportOutcome {
    /// Plain-text export report.
    Txt(ct_export::txt::TxtExportReport),
    /// HTML export report.
    Html(ct_export::html::HtmlExportReport),
    /// PDF export report.
    Pdf(ct_export::pdf::PdfExportReport),
}

/// Fatal export failure at the controller boundary.
///
/// The `Error` trait is implemented by hand for the same reason as
/// [`ImportControllerError`]: the frozen `source` field carries a `PathBuf`
/// diagnostic path rather than a chained `std::error::Error`.
#[derive(Debug, Clone)]
pub enum ExportControllerError {
    /// An exporter reported a fatal failure (IO / invalid output path /
    /// invalid options / unsupported content / renderer).
    Export {
        /// Target directory that was being written to.
        source: PathBuf,
        /// Lower-layer error, rendered for diagnostics.
        message: String,
    },
    /// The scope needs a selected node, but no selection was present.
    MissingSelection,
    /// Request is internally inconsistent (empty target, empty basename, ...).
    InvalidRequest(String),
}

impl Display for ExportControllerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Export { source, message } => {
                write!(f, "export failed for {source:?}: {message}")
            }
            Self::MissingSelection => {
                write!(f, "no selected node for the requested export scope")
            }
            Self::InvalidRequest(reason) => write!(f, "invalid export request: {reason}"),
        }
    }
}

impl std::error::Error for ExportControllerError {}

/// Resolve the scope into the lower-layer `roots` / `include_subnodes` pair.
///
/// `AllTree` exports the whole tree; node-restricted scopes require a selected
/// node id, supplied by the wiring layer through [`ExportRequest::selected`].
fn resolve_scope(
    scope: ExportScope,
    selected: Option<NodeId>,
) -> Result<(Option<Vec<NodeId>>, bool), ExportControllerError> {
    match scope {
        ExportScope::AllTree => Ok((None, true)),
        ExportScope::CurrentNode => match selected {
            Some(id) => Ok((Some(vec![id]), false)),
            None => Err(ExportControllerError::MissingSelection),
        },
        ExportScope::NodeAndSubnodes => match selected {
            Some(id) => Ok((Some(vec![id]), true)),
            None => Err(ExportControllerError::MissingSelection),
        },
    }
}

/// Dispatch an export request to `ct-export`.
///
/// The controller does not append extensions, sanitize file names, or create
/// parent directories beyond what the lower exporters own; those stay inside
/// the `ct-export` crates.
pub fn run_export(request: &ExportRequest<'_>) -> Result<ExportOutcome, ExportControllerError> {
    if request.target_dir.as_os_str().is_empty() {
        return Err(ExportControllerError::InvalidRequest(
            "target_dir is empty".to_owned(),
        ));
    }
    if request.document_basename.is_empty() {
        return Err(ExportControllerError::InvalidRequest(
            "document_basename is empty".to_owned(),
        ));
    }

    let (roots, include_subnodes) = resolve_scope(request.scope, request.selected)?;

    match request.format {
        ExportFormat::Txt => {
            let report =
                export_txt_document(request.document, &request.target_dir, &request.txt_options)
                    .map_err(|e| ExportControllerError::Export {
                        source: request.target_dir.clone(),
                        message: e.to_string(),
                    })?;
            Ok(ExportOutcome::Txt(report))
        }
        ExportFormat::Html => {
            let mut options = request.html_options.clone();
            options.roots = roots;
            options.include_subnodes = include_subnodes;
            options.document_basename = request.document_basename.clone();
            let report =
                export_html_dir(request.document, &request.target_dir, &options).map_err(|e| {
                    ExportControllerError::Export {
                        source: request.target_dir.clone(),
                        message: e.to_string(),
                    }
                })?;
            Ok(ExportOutcome::Html(report))
        }
        ExportFormat::Pdf => {
            let mut options = request.pdf_options.clone();
            options.roots = roots;
            options.include_subnodes = include_subnodes;
            options.document_basename = request.document_basename.clone();
            let report =
                export_pdf(request.document, &request.target_dir, &options).map_err(|e| {
                    ExportControllerError::Export {
                        source: request.target_dir.clone(),
                        message: e.to_string(),
                    }
                })?;
            Ok(ExportOutcome::Pdf(report))
        }
    }
}

// ---------------------------------------------------------------------------
// Command id mapping
// ---------------------------------------------------------------------------

/// Resolved import command: importer format plus whether the source is a
/// directory (registry metadata only; the lower importer enforces the type).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImportCommand {
    /// Mapped importer format.
    pub format: ImportFormat,
    /// Whether the upstream command picks a directory.
    pub is_dir: bool,
}

/// Resolved export command: output format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExportCommand {
    /// Mapped output format.
    pub format: ExportFormat,
}

/// Map a registry command id to an [`ImportCommand`]; unknown ids (including
/// the deferred CherryTree file/folder mounts, OBS-03) return `None`.
pub fn map_import_command(id: &str) -> Option<ImportCommand> {
    let command = match id {
        "import_html_file" => ImportCommand {
            format: ImportFormat::Html,
            is_dir: false,
        },
        "import_txt_file" => ImportCommand {
            format: ImportFormat::PlainText,
            is_dir: false,
        },
        "import_md_file" => ImportCommand {
            format: ImportFormat::Markdown,
            is_dir: false,
        },
        "import_tomboy" => ImportCommand {
            format: ImportFormat::Tomboy,
            is_dir: false,
        },
        "import_gnote" => ImportCommand {
            format: ImportFormat::Tomboy,
            is_dir: false,
        },
        "import_zim" => ImportCommand {
            format: ImportFormat::Zim,
            is_dir: true,
        },
        "import_keepnote" => ImportCommand {
            format: ImportFormat::KeepNote,
            is_dir: true,
        },
        "import_mempad" => ImportCommand {
            format: ImportFormat::Mempad,
            is_dir: false,
        },
        "import_indented_list" => ImportCommand {
            format: ImportFormat::IndentedList,
            is_dir: false,
        },
        "import_treepad" => ImportCommand {
            format: ImportFormat::Treepad,
            is_dir: false,
        },
        "import_leo" => ImportCommand {
            format: ImportFormat::Leo,
            is_dir: false,
        },
        "import_rednotebook" => ImportCommand {
            format: ImportFormat::RedNotebook,
            is_dir: false,
        },
        "import_notecase" => ImportCommand {
            format: ImportFormat::NoteCase,
            is_dir: false,
        },
        // `import_ct_file` / `import_ct_folder`: storage mounting, OBS-03.
        _ => return None,
    };
    Some(command)
}

/// Map a registry command id to an [`ExportCommand`]; unknown ids (including
/// the deferred CherryTree "save as" `export_ct`, OBS-03) return `None`.
pub fn map_export_command(id: &str) -> Option<ExportCommand> {
    let format = match id {
        "export_txt" => ExportFormat::Txt,
        "export_html" => ExportFormat::Html,
        "export_pdf" => ExportFormat::Pdf,
        // `export_ct`: save-as CherryTree, OBS-03.
        _ => return None,
    };
    Some(ExportCommand { format })
}

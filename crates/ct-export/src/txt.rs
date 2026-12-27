//! Plain-text exporter aligned with upstream `--export_to_txt_dir`
//! (spec `txt-export.md` v1.0).
//!
//! Two entry points:
//! - [`export_txt_document`]: export an in-memory [`ct_core::Document`].
//! - [`export_txt_dir`]: detect the source format, load it, then export.
//!
//! The module only writes `.txt` files; no index, bookmarks or resource copies
//! are produced (spec §2.6).

#[path = "txt_names.rs"]
mod txt_names;
#[path = "txt_render.rs"]
mod txt_render;
#[cfg(test)]
#[path = "txt_tests.rs"]
mod txt_tests;

use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use ct_core::{Document, NodeId};
use ct_storage::{crypt, ctb, ctd, multifile};
use thiserror::Error;

/// Options for the plain-text exporter. Mirrors upstream `CtExportOptions`
/// (`ct_types.h:330`) plus the CLI-level overwrite flag.
#[derive(Debug, Clone)]
pub struct TxtExportOptions {
    /// Prefix each exported node with a `#`-marked heading line carrying its name.
    /// Upstream default: `true`.
    pub include_node_name: bool,

    /// Mirror the node tree as subfolders (one folder per non-leaf node).
    /// Default: `false` (flat directory export).
    pub subfolders: bool,

    /// Omit the node id from generated file/folder stems. Default: `false`.
    pub exclude_node_id: bool,

    /// Also write a `.txt` for a non-empty-looking parent that has children when
    /// it would otherwise be folder-only. Default: `false`.
    pub include_empty_parents: bool,

    /// Concatenate the whole tree into a single `.txt` instead of a directory.
    /// Default: `false`.
    pub single_file: bool,

    /// Replace an existing destination directory. Default: `false` (pick a
    /// suffixed sibling, see spec §2.2).
    pub overwrite: bool,
}

impl Default for TxtExportOptions {
    /// Mirrors upstream defaults: `include_node_name = true`, all others `false`.
    fn default() -> Self {
        Self {
            include_node_name: true,
            subfolders: false,
            exclude_node_id: false,
            include_empty_parents: false,
            single_file: false,
            overwrite: false,
        }
    }
}

/// Errors surfaced by the plain-text exporter.
#[derive(Debug, Error)]
pub enum TxtExportError {
    /// Filesystem I/O failure while reading the source or writing an export file.
    #[error("I/O error at {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: io::Error,
    },

    /// The source document could not be loaded (storage / decrypt / parse failure).
    #[error("cannot load document: {0}")]
    Storage(#[source] Box<dyn std::error::Error + Send + Sync + 'static>),

    /// The source path is not a supported CherryTree document.
    #[error("unsupported document format: {0}")]
    UnsupportedFormat(PathBuf),

    /// Option combination is invalid (e.g. a password missing for an encrypted document).
    #[error("invalid export option: {0}")]
    InvalidOption(String),

    /// A destination file could not be written after all write attempts.
    #[error("write failed for {path}: {message}")]
    WriteFailed { path: PathBuf, message: String },
}

/// Report produced by a successful txt export.
#[derive(Debug, Clone)]
pub struct TxtExportReport {
    /// Actual destination directory (may be a suffixed sibling in non-overwrite mode).
    pub root_dir: PathBuf,
    /// Relative paths of every written `.txt` file, in preorder order.
    pub files: Vec<PathBuf>,
    /// Number of nodes traversed.
    pub node_count: usize,
    /// Total bytes written to `.txt` files.
    pub bytes_written: u64,
}

/// Export an in-memory [`Document`] to plain text.
///
/// `out_dir` is the target directory; in single-file mode it is the directory
/// holding the output file. The document is borrowed immutably; no anchor blob
/// or source file is copied.
pub fn export_txt_document(
    document: &Document,
    out_dir: &Path,
    options: &TxtExportOptions,
) -> Result<TxtExportReport, TxtExportError> {
    export_document(document, out_dir, options, "document")
}

/// Detect the document format from `source`, load it, then export to plain text.
///
/// `password` is used only for `.ctx` / `.ctz`; it is ignored for other
/// formats. A missing/incorrect password surfaces as
/// [`TxtExportError::Storage`] / [`TxtExportError::InvalidOption`].
pub fn export_txt_dir(
    source: &Path,
    out_dir: &Path,
    options: &TxtExportOptions,
    password: Option<&str>,
) -> Result<TxtExportReport, TxtExportError> {
    let document = load_document(source, password)?;
    let source_name = source
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "document".to_owned());
    export_document(&document, out_dir, options, &source_name)
}

/// Shared implementation for both public entry points.
fn export_document(
    document: &Document,
    out_dir: &Path,
    options: &TxtExportOptions,
    source_name: &str,
) -> Result<TxtExportReport, TxtExportError> {
    if options.single_file {
        export_single_file(document, out_dir, options, source_name)
    } else {
        export_directory(document, out_dir, options, source_name)
    }
}

/// Collect `(node id, depth)` in preorder for single-file concatenation.
fn collect_preorder(
    document: &Document,
    parent: NodeId,
    depth: usize,
    out: &mut Vec<(NodeId, usize)>,
) -> Result<(), TxtExportError> {
    let children = document
        .tree
        .children_of(parent)
        .map_err(|error| TxtExportError::Storage(Box::new(error)))?;
    for child in children {
        out.push((*child, depth));
        collect_preorder(document, *child, depth + 1, out)?;
    }
    Ok(())
}

/// Single-file export: the whole tree is concatenated into one `.txt`.
fn export_single_file(
    document: &Document,
    out_dir: &Path,
    options: &TxtExportOptions,
    source_name: &str,
) -> Result<TxtExportReport, TxtExportError> {
    fs::create_dir_all(out_dir).map_err(|error| TxtExportError::Io {
        path: out_dir.to_path_buf(),
        source: error,
    })?;

    let file_name = format!("{source_name}.txt");
    let target = out_dir.join(&file_name);
    // Upstream removes an existing regular file before rewriting (no sibling suffix).
    if target.is_file() {
        fs::remove_file(&target).map_err(|error| TxtExportError::Io {
            path: target.clone(),
            source: error,
        })?;
    }

    let mut ordered = Vec::new();
    collect_preorder(document, NodeId::ROOT, 0, &mut ordered)?;

    let mut body = String::new();
    for (id, depth) in &ordered {
        body.push_str(&txt_render::render_node(
            document,
            *id,
            *depth,
            options.include_node_name,
        ));
    }

    fs::write(&target, body.as_bytes()).map_err(|error| TxtExportError::WriteFailed {
        path: target.clone(),
        message: error.to_string(),
    })?;

    Ok(TxtExportReport {
        root_dir: out_dir.to_path_buf(),
        files: vec![PathBuf::from(file_name)],
        node_count: ordered.len(),
        bytes_written: body.len() as u64,
    })
}

/// Resolve the target root directory, applying the collision suffix or the
/// overwrite `remove_all` policy (spec §2.2). Only an existing directory enters
/// the suffix/remove branch; a regular file (or other non-directory) occupying
/// the candidate path is reported as an I/O conflict, aligned with upstream
/// `prepare_export_folder`.
fn resolve_root_dir(
    out_dir: &Path,
    base: &str,
    overwrite: bool,
) -> Result<PathBuf, TxtExportError> {
    let candidate = out_dir.join(base);
    if !candidate.exists() {
        return Ok(candidate);
    }
    if !candidate.is_dir() {
        return Err(TxtExportError::Io {
            path: candidate,
            source: io::Error::new(
                io::ErrorKind::AlreadyExists,
                "destination path exists but is not a directory",
            ),
        });
    }
    if overwrite {
        fs::remove_dir_all(&candidate).map_err(|error| TxtExportError::Io {
            path: candidate.clone(),
            source: error,
        })?;
        return Ok(candidate);
    }
    let mut counter = 2u32;
    loop {
        let sibling = out_dir.join(format!("{base}{counter:03}"));
        if !sibling.exists() {
            return Ok(sibling);
        }
        counter += 1;
    }
}

/// Directory export: flat or subfolder-mirrored layout.
fn export_directory(
    document: &Document,
    out_dir: &Path,
    options: &TxtExportOptions,
    source_name: &str,
) -> Result<TxtExportReport, TxtExportError> {
    let folder_base = format!(
        "{}_TXT",
        txt_names::clean_from_chars_not_for_filename(source_name)
    );
    let root = resolve_root_dir(out_dir, &folder_base, options.overwrite)?;
    fs::create_dir_all(&root).map_err(|error| TxtExportError::Io {
        path: root.clone(),
        source: error,
    })?;

    let mut files = Vec::new();
    let mut bytes_written = 0u64;
    let mut node_count = 0usize;
    let mut failures: Vec<(PathBuf, String)> = Vec::new();
    let mut used_names = HashSet::new();

    let root_children = document
        .tree
        .children_of(NodeId::ROOT)
        .map_err(|error| TxtExportError::Storage(Box::new(error)))?;
    for child in root_children {
        traverse(
            document,
            *child,
            0,
            &root,
            PathBuf::new(),
            options,
            &mut used_names,
            &mut files,
            &mut bytes_written,
            &mut failures,
            &mut node_count,
        )?;
    }

    if let Some((path, message)) = failures.first() {
        return Err(TxtExportError::WriteFailed {
            path: path.clone(),
            message: message.clone(),
        });
    }

    Ok(TxtExportReport {
        root_dir: root.clone(),
        files,
        node_count,
        bytes_written,
    })
}

/// Traverse one subtree. `dir` is the current target folder; `rel_dir` is that
/// folder's path relative to the export root (for reported file paths);
/// `used_names` is the stem registry for that folder (shared in flat mode,
/// fresh per subfolder).
#[allow(clippy::too_many_arguments)]
fn traverse(
    document: &Document,
    id: NodeId,
    depth: usize,
    dir: &Path,
    rel_dir: PathBuf,
    options: &TxtExportOptions,
    used_names: &mut HashSet<String>,
    files: &mut Vec<PathBuf>,
    bytes_written: &mut u64,
    failures: &mut Vec<(PathBuf, String)>,
    node_count: &mut usize,
) -> Result<(), TxtExportError> {
    let Some(entry) = document.node(id) else {
        return Ok(());
    };
    *node_count += 1;
    let master = entry
        .shared_master_id
        .and_then(|master_id| document.node(master_id))
        .unwrap_or(entry);
    let children = document
        .tree
        .children_of(id)
        .map_err(|error| TxtExportError::Storage(Box::new(error)))?;
    let has_children = !children.is_empty();

    let child_dir: PathBuf;
    let child_rel_dir: PathBuf;

    if options.subfolders {
        let raw_stem = if options.exclude_node_id {
            entry.data.name.clone()
        } else {
            format!("{}_{}", entry.data.name, id)
        };
        let stem = txt_names::unique_export_stem(&raw_stem, used_names, !options.exclude_node_id);

        let write_file = !has_children
            || options.include_empty_parents
            || !txt_render::node_is_empty(&master.content);
        if write_file {
            let file_rel = format!("{stem}.txt");
            let relative = rel_dir.join(&file_rel);
            let target = dir.join(&file_rel);
            let text = txt_render::render_node(document, id, depth, options.include_node_name);
            match fs::write(&target, text.as_bytes()) {
                Ok(()) => {
                    files.push(relative);
                    *bytes_written += text.len() as u64;
                }
                Err(error) => failures.push((target, error.to_string())),
            }
        }

        if has_children {
            child_dir = dir.join(&stem);
            child_rel_dir = rel_dir.join(&stem);
            if let Err(error) = fs::create_dir_all(&child_dir) {
                failures.push((child_dir.clone(), error.to_string()));
            }
        } else {
            child_dir = dir.to_path_buf();
            child_rel_dir = rel_dir;
        }
    } else {
        let stem = if options.exclude_node_id {
            txt_names::unique_export_stem(
                &txt_names::hierarchical_name(&document.tree, id, false),
                used_names,
                true,
            )
        } else {
            txt_names::hierarchical_name(&document.tree, id, true)
        };
        let file_rel = format!("{stem}.txt");
        let relative = rel_dir.join(&file_rel);
        let target = dir.join(&file_rel);
        let text = txt_render::render_node(document, id, depth, options.include_node_name);
        match fs::write(&target, text.as_bytes()) {
            Ok(()) => {
                files.push(relative);
                *bytes_written += text.len() as u64;
            }
            Err(error) => failures.push((target, error.to_string())),
        }
        child_dir = dir.to_path_buf();
        child_rel_dir = rel_dir;
    }

    let mut child_used = HashSet::new();
    let registry = if options.subfolders {
        &mut child_used
    } else {
        used_names
    };
    for child in children {
        traverse(
            document,
            *child,
            depth + 1,
            &child_dir,
            child_rel_dir.clone(),
            options,
            registry,
            files,
            bytes_written,
            failures,
            node_count,
        )?;
    }
    Ok(())
}

/// Load the source document according to its detected format.
fn load_document(source: &Path, password: Option<&str>) -> Result<Document, TxtExportError> {
    if !source.exists() {
        return Err(TxtExportError::Io {
            path: source.to_path_buf(),
            source: io::Error::new(io::ErrorKind::NotFound, "source document not found"),
        });
    }
    if source.is_dir() {
        return multifile::load_multifile(source)
            .map_err(|error| TxtExportError::Storage(Box::new(error)))
            .map(|result| result.document);
    }

    let extension = source
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match extension.as_str() {
        "ctb" => ctb::load_ctb(source)
            .map_err(|error| TxtExportError::Storage(Box::new(error)))
            .map(|result| result.document),
        "ctd" => ctd::load_ctd(source)
            .map_err(|error| TxtExportError::Storage(Box::new(error)))
            .map(|result| result.document),
        "ctx" | "ctz" => {
            let password = password.ok_or_else(|| {
                TxtExportError::InvalidOption(
                    "missing password for encrypted .ctx/.ctz document".to_owned(),
                )
            })?;
            crypt::load_encrypted(source, password)
                .map_err(|error| TxtExportError::Storage(Box::new(error)))
                .map(|result| result.document)
        }
        _ => Err(TxtExportError::UnsupportedFormat(source.to_path_buf())),
    }
}

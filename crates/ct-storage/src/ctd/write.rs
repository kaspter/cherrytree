//! `.ctd` XML writer (T2.2): `Document` -> single-file plaintext XML.
//!
//! The frozen contract lives in `docs/rust/spec/ctd-write.md`. This module only
//! serializes the in-memory model; it never touches the read side (`read.rs`),
//! never reads the system clock, never sanitizes file names, and writes no
//! backup. The public surface is [`render_ctd`], [`save_ctd`] and
//! [`CtdWriteError`].

use std::collections::HashSet;
use std::io;
use std::path::{Path, PathBuf};

use ct_core::{Document, NodeId, NodeTree};
use thiserror::Error;

use super::write_anchors;

/// Errors returned while serializing or persisting a `.ctd` document.
///
/// The set of variants is frozen by `ctd-write.md` §1.3; no additional public
/// variant may be introduced without an A0/A1 spec change.
#[derive(Debug, Error)]
pub enum CtdWriteError {
    /// Filesystem failure while creating/writing/syncing/renaming the temp file.
    #[error("cannot write {path}: {source}")]
    Io {
        /// Target path the caller requested.
        path: PathBuf,
        /// Underlying I/O error.
        #[source]
        source: io::Error,
    },

    /// Target path is unusable: empty path, parent missing or not a directory,
    /// or illegal path component.
    #[error("invalid path {path}: {reason}")]
    InvalidPath {
        /// Path the caller requested.
        path: PathBuf,
        /// Short diagnostic reason.
        reason: String,
    },

    /// Document invariant violated: non-positive node id, duplicate id,
    /// invalid bookmark id, or another structural problem.
    #[error("invalid document: {0}")]
    InvalidDocument(String),

    /// Shared node `node_id` references a master absent from the tree.
    #[error("shared node {node_id} references missing master {master_id}")]
    MissingMaster {
        /// Shared node id.
        node_id: i64,
        /// Referenced (absent) master id.
        master_id: i64,
    },

    /// Shared-master inheritance contains a cycle (self-loop included).
    #[error("shared node master cycle involving node {0}")]
    SharedMasterCycle(i64),

    /// Anchor offset exceeds the node's plain-text scalar length.
    #[error("node {node_id} anchor offset {offset} exceeds text length {text_len}")]
    InvalidAnchorOffset {
        /// Node containing the anchor.
        node_id: i64,
        /// Normalized anchor offset from the model.
        offset: usize,
        /// Plain text scalar length.
        text_len: usize,
    },

    /// Table payload is empty or has no `<row>`/`<cell>`.
    #[error("node {node_id} offset {offset} has invalid table: {reason}")]
    InvalidTable {
        /// Node containing the table.
        node_id: i64,
        /// Normalized anchor offset.
        offset: usize,
        /// Short diagnostic reason.
        reason: String,
    },

    /// Persisted-only model element reached the writer (e.g. transient `Link`
    /// anchor), or a model field this backend cannot serialize.
    #[error("unsupported model element: {0}")]
    Unsupported(String),

    /// Illegal XML 1.0 control character in text/attribute.
    #[error("node {node_id} contains illegal control character U+{codepoint:04X}")]
    InvalidControlChar {
        /// Owning node id; `0` for node-less diagnostics (bookmarks).
        node_id: i64,
        /// Offending Unicode scalar.
        codepoint: u32,
    },

    /// `ct-core` tree invariant failure propagated from the model.
    #[error(transparent)]
    Core(#[from] ct_core::CoreError),
}

/// Render the whole document to a `.ctd` XML string (UTF-8, no BOM).
///
/// Pure in-memory serialization: this function never touches the filesystem.
/// Validation failures leave no partial XML behind; the returned `String` is
/// only produced after all checks pass.
pub fn render_ctd(document: &Document) -> Result<String, CtdWriteError> {
    validate(document)?;

    let mut out = String::with_capacity(256);
    out.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    out.push_str("<cherrytree>\n");
    write_bookmarks(&mut out, document)?;
    for child in document.tree.children_of(NodeId::ROOT)? {
        write_node(&document.tree, *child, 1, &mut out)?;
    }
    out.push_str("</cherrytree>\n");
    Ok(out)
}

/// Atomically save the document to `path` as a single-file `.ctd` XML.
///
/// Renders in memory first, then writes a same-directory temporary file,
/// flushes/syncs it, and renames it onto the target. On failure the original
/// target file (if any) is left byte-identical and the temp file is removed by
/// the tempfile crate on drop. No backup copy is made.
pub fn save_ctd(path: impl AsRef<Path>, document: &Document) -> Result<(), CtdWriteError> {
    let xml = render_ctd(document)?;

    let path = path.as_ref();
    if path.as_os_str().is_empty() {
        return Err(CtdWriteError::InvalidPath {
            path: path.to_path_buf(),
            reason: "path is empty".to_owned(),
        });
    }
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    if !parent.exists() {
        return Err(CtdWriteError::InvalidPath {
            path: path.to_path_buf(),
            reason: "parent directory does not exist".to_owned(),
        });
    }
    if !parent.is_dir() {
        return Err(CtdWriteError::InvalidPath {
            path: path.to_path_buf(),
            reason: "parent is not a directory".to_owned(),
        });
    }

    let mut temp = tempfile::Builder::new()
        .prefix(".ctd-")
        .suffix(".tmp")
        .tempfile_in(parent)
        .map_err(|source| CtdWriteError::Io {
            path: path.to_path_buf(),
            source,
        })?;
    io::Write::write_all(&mut temp, xml.as_bytes()).map_err(|source| CtdWriteError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    io::Write::flush(&mut temp).map_err(|source| CtdWriteError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    temp.as_file_mut()
        .sync_all()
        .map_err(|source| CtdWriteError::Io {
            path: path.to_path_buf(),
            source,
        })?;
    temp.persist(path).map_err(|err| CtdWriteError::Io {
        path: path.to_path_buf(),
        source: err.error,
    })?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Pre-save validation (ctd-write.md §7.1).
// ---------------------------------------------------------------------------

fn validate(document: &Document) -> Result<(), CtdWriteError> {
    let mut seen = HashSet::new();
    for id in document.tree.node_ids() {
        if id.raw() <= 0 {
            return Err(CtdWriteError::InvalidDocument(format!(
                "node id {} is not positive",
                id.raw()
            )));
        }
        if !seen.insert(id) {
            return Err(CtdWriteError::InvalidDocument(format!(
                "duplicate node id {}",
                id.raw()
            )));
        }
    }

    for id in document.tree.node_ids() {
        validate_shared_chain(&document.tree, id)?;
    }

    for bookmark in &document.bookmarks {
        if bookmark.node_id.raw() <= 0 {
            return Err(CtdWriteError::InvalidDocument(format!(
                "bookmark id {} is not positive",
                bookmark.node_id.raw()
            )));
        }
    }

    for id in document.tree.node_ids() {
        let entry = document
            .tree
            .get(id)
            .ok_or_else(|| CtdWriteError::InvalidDocument(format!("node {id} missing")))?;
        if entry.shared_master_id.is_some() {
            continue;
        }
        check_control_char(id.raw(), &entry.data.name)?;
        check_control_char(id.raw(), &entry.data.tags)?;
        check_control_char(id.raw(), &entry.data.syntax)?;
        write_anchors::validate_content(&entry.content, id.raw())?;
    }
    Ok(())
}

fn validate_shared_chain(tree: &NodeTree, start: NodeId) -> Result<(), CtdWriteError> {
    let entry = tree
        .get(start)
        .ok_or_else(|| CtdWriteError::MissingMaster {
            node_id: start.raw(),
            master_id: start.raw(),
        })?;
    if entry.shared_master_id.is_none() {
        return Ok(());
    }

    let mut path: Vec<NodeId> = Vec::new();
    let mut current = start;
    loop {
        if path.contains(&current) {
            return Err(CtdWriteError::SharedMasterCycle(current.raw()));
        }
        let current_entry = tree
            .get(current)
            .ok_or_else(|| CtdWriteError::MissingMaster {
                node_id: current.raw(),
                master_id: current.raw(),
            })?;
        match current_entry.shared_master_id {
            Some(master_id) => {
                if !tree.contains(master_id) {
                    return Err(CtdWriteError::MissingMaster {
                        node_id: current.raw(),
                        master_id: master_id.raw(),
                    });
                }
                path.push(current);
                current = master_id;
            }
            None => break,
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Node rendering.
// ---------------------------------------------------------------------------

fn write_bookmarks(out: &mut String, document: &Document) -> Result<(), CtdWriteError> {
    let mut list = String::new();
    for bookmark in &document.bookmarks {
        if bookmark.node_id.raw() <= 0 {
            return Err(CtdWriteError::InvalidDocument(format!(
                "bookmark id {} is not positive",
                bookmark.node_id.raw()
            )));
        }
        if !list.is_empty() {
            list.push(',');
        }
        list.push_str(&bookmark.node_id.raw().to_string());
    }
    out.push_str(&format!("  <bookmarks list=\"{}\"/>\n", escape_attr(&list)));
    Ok(())
}

fn write_node(
    tree: &NodeTree,
    id: NodeId,
    depth: usize,
    out: &mut String,
) -> Result<(), CtdWriteError> {
    let entry = tree
        .get(id)
        .ok_or_else(|| CtdWriteError::InvalidDocument(format!("node {id} missing")))?;
    let indent = "  ".repeat(depth);

    let master = entry.shared_master_id.filter(|master| master.raw() > 0);
    match master {
        Some(master_id) => {
            out.push_str(&format!(
                "{indent}<node unique_id=\"{}\" master_id=\"{}\">\n",
                id.raw(),
                master_id.raw()
            ));
            for child in tree.children_of(id)? {
                write_node(tree, *child, depth + 1, out)?;
            }
            out.push_str(&format!("{indent}</node>\n"));
        }
        None => {
            let data = &entry.data;
            let foreground = data
                .foreground_rgb24
                .map(|rgb| rgb.to_hex_string())
                .unwrap_or_default();
            out.push_str(&format!(
                "{indent}<node unique_id=\"{id}\" master_id=\"0\" name=\"{name}\" \
                 prog_lang=\"{prog_lang}\" tags=\"{tags}\" readonly=\"{readonly}\" \
                 nosearch_me=\"{nosearch_me}\" nosearch_ch=\"{nosearch_ch}\" \
                 custom_icon_id=\"{icon}\" is_bold=\"{bold}\" is_italic=\"{italic}\" \
                 is_underline=\"{underline}\" is_strikethrough=\"{strike}\" \
                 foreground=\"{foreground}\" ts_creation=\"{creation}\" \
                 ts_lastsave=\"{lastsave}\">\n",
                id = id.raw(),
                name = escape_attr(&data.name),
                prog_lang = escape_attr(&data.syntax),
                tags = escape_attr(&data.tags),
                readonly = bool_flag(data.is_readonly),
                nosearch_me = bool_flag(data.exclude_me_from_search),
                nosearch_ch = bool_flag(data.exclude_children_from_search),
                icon = data.custom_icon_id,
                bold = bool_flag(data.is_bold),
                italic = bool_flag(data.is_italic),
                underline = bool_flag(data.is_underline),
                strike = bool_flag(data.is_strikethrough),
                foreground = escape_attr(&foreground),
                creation = data.ts_creation,
                lastsave = data.ts_last_save,
            ));

            let slots = write_anchors::render_slots(&entry.content);
            if !slots.is_empty() {
                out.push_str(&slots);
                out.push('\n');
            }
            write_anchors::render_anchors(out, &entry.content, depth + 1)?;

            for child in tree.children_of(id)? {
                write_node(tree, *child, depth + 1, out)?;
            }
            out.push_str(&format!("{indent}</node>\n"));
        }
    }
    Ok(())
}

fn bool_flag(value: bool) -> &'static str {
    if value { "1" } else { "0" }
}

// ---------------------------------------------------------------------------
// Escaping (ctd-write.md §6).
// ---------------------------------------------------------------------------

/// Escape element text: `& < >`; everything else passes through verbatim.
pub(crate) fn escape_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            other => out.push(other),
        }
    }
    out
}

/// Escape an attribute value: `& < > "` plus `\n \r \t` as numeric references.
pub(crate) fn escape_attr(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\n' => out.push_str("&#10;"),
            '\r' => out.push_str("&#13;"),
            '\t' => out.push_str("&#9;"),
            other => out.push(other),
        }
    }
    out
}

/// Reject XML 1.0 illegal control characters (`ctd-write.md` §6.3).
pub(crate) fn check_control_char(node_id: i64, text: &str) -> Result<(), CtdWriteError> {
    for ch in text.chars() {
        let codepoint = ch as u32;
        let illegal = matches!(
            codepoint,
            0x00..=0x08 | 0x0B | 0x0C | 0x0E..=0x1F | 0x7F
        );
        if illegal {
            return Err(CtdWriteError::InvalidControlChar { node_id, codepoint });
        }
    }
    Ok(())
}

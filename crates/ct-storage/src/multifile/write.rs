//! Writer for directory-based multi-file storage (T2.3).
//!
//! The frozen contract lives in `docs/rust/spec/encrypted-multifile-write.md`.
//! The whole tree is rendered into a sibling temporary mirror directory and
//! switched in atomically; node XML follows the `.ctd` single-node shape, while
//! PNG/embedded-file blobs are content-addressed external files. This module
//! never touches the read side, never sanitizes file names, and writes no
//! `.before` backup directory.

use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use ct_core::{
    AnchorExpandedState, AnchoredObject, Block, CodeBox, Document, EmbeddedFile, ImageAnchor,
    ImageLatex, ImagePng, NodeContent, NodeEntry, NodeId, NodeTree, PLAIN_TEXT_SYNTAX, Table,
};
use ct_format::render_node_markup;
use sha2::{Digest, Sha256};
use tempfile::{Builder, TempDir};
use thiserror::Error;

use super::read::{BOOKMARKS_LST, NODE_XML, SUBNODES_LST};
use crate::ctd::write::{CtdWriteError, escape_attr, escape_text};

/// Errors raised while writing a directory-based multi-file document.
///
/// The variant set is frozen by `encrypted-multifile-write.md` §2.3.2.
#[derive(Debug, Error)]
pub enum MultifileWriteError {
    /// Target path is unusable: empty path, parent missing or not a directory,
    /// target is a symbolic link or non-directory, or illegal path component.
    #[error("invalid path {path}: {reason}")]
    InvalidPath {
        /// Path the caller requested.
        path: PathBuf,
        /// Short diagnostic reason.
        reason: String,
    },

    /// Filesystem / directory / file / rename / cleanup failure.
    #[error("cannot write {path}: {source}")]
    Io {
        /// Target path the caller requested.
        path: PathBuf,
        /// Underlying I/O error.
        #[source]
        source: io::Error,
    },

    /// Document invariant that cannot be persisted (illegal/duplicate id,
    /// unsupported model element, blob size violation).
    #[error("invalid document: {0}")]
    InvalidDocument(String),

    /// Shared node references a master absent from the tree.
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

    /// Anchor normalized offset exceeds the node's plain-text scalar length.
    #[error("node {node_id} anchor offset {offset} exceeds text length {text_len}")]
    InvalidAnchorOffset {
        /// Node containing the anchor.
        node_id: i64,
        /// Normalized anchor offset from the model.
        offset: usize,
        /// Plain text scalar length.
        text_len: usize,
    },

    /// Table payload has no `<row>`/`<cell>` (KD-02 write-side tightening).
    #[error("node {node_id} offset {offset} has invalid table: {reason}")]
    InvalidTable {
        /// Node containing the table.
        node_id: i64,
        /// Normalized anchor offset.
        offset: usize,
        /// Short diagnostic reason.
        reason: String,
    },

    /// Persisted-only model element reached the writer (transient `Link`,
    /// unknown future variant).
    #[error("unsupported model element: {0}")]
    Unsupported(String),

    /// Illegal XML 1.0 control character in text/attribute.
    #[error("node {node_id} contains illegal control character U+{codepoint:04X}")]
    InvalidControlChar {
        /// Owning node id.
        node_id: i64,
        /// Offending Unicode scalar.
        codepoint: u32,
    },

    /// Node XML serialization failure carried over from the `.ctd` writer primitives.
    #[error(transparent)]
    Xml(#[from] CtdWriteError),

    /// `ct-core` tree invariant failure propagated from the model.
    #[error(transparent)]
    Core(#[from] ct_core::CoreError),
}

/// Persist the document as a directory-based multi-file storage under `path`.
///
/// The whole tree is rendered into a sibling temporary directory and switched
/// in atomically; on failure the original target directory, if any, is left
/// untouched and the temporary directory is removed.
pub fn save_multifile(
    path: impl AsRef<Path>,
    document: &Document,
) -> Result<(), MultifileWriteError> {
    let path = path.as_ref();
    validate_target(path)?;
    validate_document(document)?;

    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."));

    let mirror = Builder::new()
        .prefix(".ct-mf-tmp-")
        .tempdir_in(parent)
        .map_err(|source| MultifileWriteError::Io {
            path: path.to_path_buf(),
            source,
        })?;

    write_tree(document, mirror.path())?;
    switch_target(path, mirror)
}

// ---------------------------------------------------------------------------
// Target validation (§3.2 step 1).
// ---------------------------------------------------------------------------

fn validate_target(path: &Path) -> Result<(), MultifileWriteError> {
    if path.as_os_str().is_empty() {
        return Err(MultifileWriteError::InvalidPath {
            path: path.to_path_buf(),
            reason: "path is empty".to_owned(),
        });
    }
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    if !parent.exists() {
        return Err(MultifileWriteError::InvalidPath {
            path: path.to_path_buf(),
            reason: "parent directory does not exist".to_owned(),
        });
    }
    if !parent.is_dir() {
        return Err(MultifileWriteError::InvalidPath {
            path: path.to_path_buf(),
            reason: "parent is not a directory".to_owned(),
        });
    }
    if let Ok(metadata) = fs::symlink_metadata(path) {
        if metadata.file_type().is_symlink() {
            return Err(MultifileWriteError::InvalidPath {
                path: path.to_path_buf(),
                reason: "target must not be a symbolic link".to_owned(),
            });
        }
        if !metadata.is_dir() {
            return Err(MultifileWriteError::InvalidPath {
                path: path.to_path_buf(),
                reason: "target is not a directory".to_owned(),
            });
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Pre-save validation (§3.2 step 2, ctd-write.md §7.1).
// ---------------------------------------------------------------------------

fn validate_document(document: &Document) -> Result<(), MultifileWriteError> {
    let mut seen = HashSet::new();
    for id in document.tree.node_ids() {
        if id.raw() <= 0 {
            return Err(MultifileWriteError::InvalidDocument(format!(
                "node id {} is not positive",
                id.raw()
            )));
        }
        if !seen.insert(id) {
            return Err(MultifileWriteError::InvalidDocument(format!(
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
            return Err(MultifileWriteError::InvalidDocument(format!(
                "bookmark id {} is not positive",
                bookmark.node_id.raw()
            )));
        }
    }

    for id in document.tree.node_ids() {
        let entry = document
            .tree
            .get(id)
            .ok_or_else(|| MultifileWriteError::InvalidDocument(format!("node {id} missing")))?;
        if entry.shared_master_id.is_some() {
            continue;
        }
        check_control(id.raw(), &entry.data.name)?;
        check_control(id.raw(), &entry.data.tags)?;
        check_control(id.raw(), &entry.data.syntax)?;
        validate_content(id.raw(), entry)?;
    }
    Ok(())
}

fn validate_shared_chain(tree: &NodeTree, start: NodeId) -> Result<(), MultifileWriteError> {
    let entry = tree
        .get(start)
        .ok_or_else(|| MultifileWriteError::MissingMaster {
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
            return Err(MultifileWriteError::SharedMasterCycle(current.raw()));
        }
        let current_entry =
            tree.get(current)
                .ok_or_else(|| MultifileWriteError::MissingMaster {
                    node_id: current.raw(),
                    master_id: current.raw(),
                })?;
        match current_entry.shared_master_id {
            Some(master_id) => {
                if !tree.contains(master_id) {
                    return Err(MultifileWriteError::MissingMaster {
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

fn validate_content(node_id: i64, entry: &NodeEntry) -> Result<(), MultifileWriteError> {
    let content = &entry.content;
    let text_len = content.char_len();

    for block in &content.blocks {
        scan_block(node_id, block)?;
    }

    for anchor in &content.anchors {
        if !anchor.is_persisted() {
            return Err(MultifileWriteError::Unsupported(
                "transient link anchor must not be persisted".to_owned(),
            ));
        }
        let offset = anchor.char_offset();
        if offset > text_len {
            return Err(MultifileWriteError::InvalidAnchorOffset {
                node_id,
                offset,
                text_len,
            });
        }
        match anchor {
            AnchoredObject::CodeBox(box_) => {
                check_control(node_id, &box_.text)?;
                check_control(node_id, &box_.syntax)?;
            }
            AnchoredObject::TableHeavy(table) | AnchoredObject::TableLight(table) => {
                validate_table(node_id, offset, table)?;
                check_control(node_id, &table.text)?;
            }
            AnchoredObject::ImagePng(image) => check_control(node_id, &image.link)?,
            AnchoredObject::ImageAnchor(anchor) => check_control(node_id, &anchor.anchor_name)?,
            AnchoredObject::ImageLatex(latex) => check_control(node_id, &latex.latex)?,
            AnchoredObject::ImageEmbFile(file) => {
                if file.file_name.is_empty() {
                    return Err(MultifileWriteError::Unsupported(
                        "embedded file has an empty file_name".to_owned(),
                    ));
                }
                check_control(node_id, &file.file_name)?;
            }
            AnchoredObject::Link(_) => unreachable!("persistence checked above"),
        }
    }
    Ok(())
}

fn scan_block(node_id: i64, block: &Block) -> Result<(), MultifileWriteError> {
    for span in &block.spans {
        check_control(node_id, &span.text)?;
        if let Some(link) = &span.style.link {
            check_control(node_id, link)?;
        }
        if let Some(foreground) = &span.style.foreground {
            check_control(node_id, foreground)?;
        }
        if let Some(background) = &span.style.background {
            check_control(node_id, background)?;
        }
    }
    Ok(())
}

fn validate_table(node_id: i64, offset: usize, table: &Table) -> Result<(), MultifileWriteError> {
    if table.text.trim().is_empty() {
        return Err(MultifileWriteError::InvalidTable {
            node_id,
            offset,
            reason: "table snippet is empty".to_owned(),
        });
    }
    if !table.text.contains("<row") {
        return Err(MultifileWriteError::InvalidTable {
            node_id,
            offset,
            reason: "table has no <row>".to_owned(),
        });
    }
    if !table.text.contains("<cell") {
        return Err(MultifileWriteError::InvalidTable {
            node_id,
            offset,
            reason: "table row has no <cell>".to_owned(),
        });
    }
    Ok(())
}

fn check_control(node_id: i64, text: &str) -> Result<(), MultifileWriteError> {
    crate::ctd::write::check_control_char(node_id, text).map_err(|error| match error {
        CtdWriteError::InvalidControlChar { node_id, codepoint } => {
            MultifileWriteError::InvalidControlChar { node_id, codepoint }
        }
        other => MultifileWriteError::Xml(other),
    })
}

// ---------------------------------------------------------------------------
// Tree assembly in the mirror directory.
// ---------------------------------------------------------------------------

fn write_tree(document: &Document, root: &Path) -> Result<(), MultifileWriteError> {
    let root_ids: Vec<i64> = document
        .tree
        .children_of(NodeId::ROOT)?
        .iter()
        .map(|id| id.raw())
        .collect();
    write_id_list(root.join(SUBNODES_LST), &root_ids)?;

    if !document.bookmarks.is_empty() {
        let bookmark_ids: Vec<i64> = document
            .bookmarks
            .iter()
            .map(|bookmark| bookmark.node_id.raw())
            .collect();
        write_id_list(root.join(BOOKMARKS_LST), &bookmark_ids)?;
    }

    for id in document.tree.children_of(NodeId::ROOT)? {
        write_node(document, *id, root)?;
    }
    Ok(())
}

fn write_node(
    document: &Document,
    id: NodeId,
    parent_dir: &Path,
) -> Result<(), MultifileWriteError> {
    let entry = document
        .tree
        .get(id)
        .ok_or_else(|| MultifileWriteError::InvalidDocument(format!("node {id} missing")))?;
    let dir = parent_dir.join(id.raw().to_string());
    fs::create_dir_all(&dir).map_err(|source| MultifileWriteError::Io {
        path: dir.clone(),
        source,
    })?;

    let xml = render_node_xml(id, entry)?;
    fs::write(dir.join(NODE_XML), xml.as_bytes()).map_err(|source| MultifileWriteError::Io {
        path: dir.join(NODE_XML),
        source,
    })?;

    if entry.shared_master_id.is_none() {
        write_blobs(entry, &dir)?;
    }

    let children: Vec<NodeId> = document.tree.children_of(id)?.to_vec();
    if !children.is_empty() {
        let child_ids: Vec<i64> = children.iter().map(|child| child.raw()).collect();
        write_id_list(dir.join(SUBNODES_LST), &child_ids)?;
    }
    for child in children {
        write_node(document, child, &dir)?;
    }
    Ok(())
}

fn write_id_list(path: PathBuf, ids: &[i64]) -> Result<(), MultifileWriteError> {
    let body = ids.iter().map(i64::to_string).collect::<Vec<_>>().join(",");
    fs::write(&path, body.as_bytes()).map_err(|source| MultifileWriteError::Io { path, source })
}

// ---------------------------------------------------------------------------
// Per-node XML (ctd-write.md §3/§4/§6, with external blobs per §1.2.7–1.2.9).
// ---------------------------------------------------------------------------

fn render_node_xml(id: NodeId, entry: &NodeEntry) -> Result<String, MultifileWriteError> {
    let mut out = String::with_capacity(256);
    out.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    out.push_str("<cherrytree>\n");

    let master = entry.shared_master_id.filter(|master| master.raw() > 0);
    match master {
        Some(master_id) => {
            out.push_str(&format!(
                "  <node unique_id=\"{}\" master_id=\"{}\"/>\n",
                id.raw(),
                master_id.raw()
            ));
        }
        None => {
            let data = &entry.data;
            let foreground = data
                .foreground_rgb24
                .map(|rgb| rgb.to_hex_string())
                .unwrap_or_default();
            out.push_str(&format!(
                "  <node unique_id=\"{id}\" master_id=\"0\" name=\"{name}\" \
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

            let slots = render_slots(&entry.content);
            if !slots.is_empty() {
                out.push_str("    ");
                out.push_str(&slots);
                out.push('\n');
            }
            render_anchors(&mut out, entry)?;
            out.push_str("  </node>\n");
        }
    }
    out.push_str("</cherrytree>\n");
    Ok(out)
}

/// Render the node's `<rich_text>` slot sequence, stripping the declaration and
/// `<node>` wrapper that [`render_node_markup`] adds (mirrors the ctd primitive).
fn render_slots(content: &NodeContent) -> String {
    let markup = render_node_markup(content);
    let after_decl = markup
        .split_once('\n')
        .map(|(_, rest)| rest)
        .unwrap_or(&markup);
    let inner = after_decl.strip_prefix("<node>").unwrap_or(after_decl);
    inner.strip_suffix("</node>").unwrap_or(inner).to_owned()
}

fn render_anchors(out: &mut String, entry: &NodeEntry) -> Result<(), MultifileWriteError> {
    let indent = "    ";
    for (k, anchor) in entry.content.anchors.iter().enumerate() {
        if !anchor.is_persisted() {
            return Err(MultifileWriteError::Unsupported(
                "transient link anchor must not be persisted".to_owned(),
            ));
        }
        let raw_offset = anchor.char_offset() + k;
        match anchor {
            AnchoredObject::CodeBox(box_) => render_codebox(out, indent, box_, raw_offset),
            AnchoredObject::TableHeavy(table) => {
                render_table(out, indent, table, raw_offset, false)
            }
            AnchoredObject::TableLight(table) => render_table(out, indent, table, raw_offset, true),
            AnchoredObject::ImagePng(image) => render_png(out, indent, image, raw_offset),
            AnchoredObject::ImageAnchor(anchor) => render_anchor(out, indent, anchor, raw_offset),
            AnchoredObject::ImageLatex(latex) => render_latex(out, indent, latex, raw_offset),
            AnchoredObject::ImageEmbFile(file) => render_embfile(out, indent, file, raw_offset),
            AnchoredObject::Link(_) => unreachable!("persistence checked above"),
        }
    }
    Ok(())
}

fn render_codebox(out: &mut String, indent: &str, box_: &CodeBox, raw_offset: usize) {
    let syntax = if box_.syntax.is_empty() {
        PLAIN_TEXT_SYNTAX
    } else {
        box_.syntax.as_str()
    };
    out.push_str(&format!(
        "{indent}<codebox char_offset=\"{raw_offset}\" justification=\"{justification}\" \
         frame_width=\"{width}\" frame_height=\"{height}\" width_in_pixels=\"{width_px}\" \
         syntax_highlighting=\"{syntax}\" highlight_brackets=\"{brackets}\" \
         show_line_numbers=\"{linenum}\">{text}</codebox>\n",
        justification = box_.justification.as_str(),
        width = box_.width,
        height = box_.height,
        width_px = bool_flag(box_.width_in_pixels),
        syntax = escape_attr(syntax),
        brackets = bool_flag(box_.highlight_brackets),
        linenum = bool_flag(box_.show_line_numbers),
        text = escape_text(&box_.text),
    ));
}

fn render_table(out: &mut String, indent: &str, table: &Table, raw_offset: usize, is_light: bool) {
    let col_widths = extract_col_widths(&table.text);
    let light_attr = if is_light { " is_light=\"1\"" } else { "" };
    out.push_str(&format!(
        "{indent}<table char_offset=\"{raw_offset}\" justification=\"{justification}\" \
         col_min=\"{col_min}\" col_max=\"{col_max}\" col_widths=\"{col_widths}\"{light_attr}>{inner}</table>\n",
        justification = table.justification.as_str(),
        col_min = table.col_min,
        col_max = table.col_max,
        col_widths = escape_attr(&col_widths),
        inner = table_inner(&table.text),
    ));
}

fn render_png(out: &mut String, indent: &str, image: &ImagePng, raw_offset: usize) {
    let hash = sha256_hex(&image.png);
    out.push_str(&format!(
        "{indent}<encoded_png char_offset=\"{raw_offset}\" justification=\"{justification}\" \
         link=\"{link}\" sha256sum=\"{hash}\"/>\n",
        justification = image.justification.as_str(),
        link = escape_attr(&image.link),
    ));
}

fn render_anchor(out: &mut String, indent: &str, anchor: &ImageAnchor, raw_offset: usize) {
    let state = match anchor.state {
        AnchorExpandedState::Collapsed => " state=\"coll\"",
        _ => "",
    };
    out.push_str(&format!(
        "{indent}<encoded_png char_offset=\"{raw_offset}\" justification=\"{justification}\" \
         anchor=\"{anchor_name}\"{state}/>\n",
        justification = anchor.justification.as_str(),
        anchor_name = escape_attr(&anchor.anchor_name),
    ));
}

fn render_latex(out: &mut String, indent: &str, latex: &ImageLatex, raw_offset: usize) {
    out.push_str(&format!(
        "{indent}<encoded_png char_offset=\"{raw_offset}\" justification=\"{justification}\" \
         filename=\"__ct_special.tex\">{source}</encoded_png>\n",
        justification = latex.justification.as_str(),
        source = escape_text(&latex.latex),
    ));
}

fn render_embfile(out: &mut String, indent: &str, file: &EmbeddedFile, raw_offset: usize) {
    let hash = sha256_hex(&file.blob);
    out.push_str(&format!(
        "{indent}<encoded_png char_offset=\"{raw_offset}\" justification=\"{justification}\" \
         filename=\"{name}\" time=\"{time}\" sha256sum=\"{hash}\"/>\n",
        justification = file.justification.as_str(),
        name = escape_attr(&file.file_name),
        time = file.time,
    ));
}

// ---------------------------------------------------------------------------
// External blobs (§1.2.7–1.2.10).
// ---------------------------------------------------------------------------

fn write_blobs(entry: &NodeEntry, dir: &Path) -> Result<(), MultifileWriteError> {
    for anchor in &entry.content.anchors {
        match anchor {
            AnchoredObject::ImagePng(image) => {
                let hash = sha256_hex(&image.png);
                write_blob_if_absent(dir, &format!("{hash}.png"), &image.png)?;
            }
            AnchoredObject::ImageEmbFile(file) => {
                let hash = sha256_hex(&file.blob);
                let file_name = match emb_file_extension(&file.file_name) {
                    Some(ext) => format!("{hash}{ext}"),
                    None => hash,
                };
                write_blob_if_absent(dir, &file_name, &file.blob)?;
            }
            AnchoredObject::ImageAnchor(_)
            | AnchoredObject::ImageLatex(_)
            | AnchoredObject::TableHeavy(_)
            | AnchoredObject::TableLight(_)
            | AnchoredObject::CodeBox(_) => {}
            AnchoredObject::Link(_) => unreachable!("persistence checked above"),
        }
    }
    Ok(())
}

fn write_blob_if_absent(dir: &Path, name: &str, blob: &[u8]) -> Result<(), MultifileWriteError> {
    let path = dir.join(name);
    if let Ok(metadata) = fs::symlink_metadata(&path) {
        if metadata.file_type().is_symlink() || !metadata.is_file() {
            return Err(MultifileWriteError::InvalidPath {
                path,
                reason: "blob entry is not a regular file".to_owned(),
            });
        }
        // Content-addressed: an existing regular file with this name already
        // holds the same digest; do not rewrite it.
        return Ok(());
    }
    fs::write(&path, blob).map_err(|source| MultifileWriteError::Io { path, source })
}

/// Extension of an embedded file name, taken from the basename and kept in
/// original case; returns `None` when the name has no extension.
fn emb_file_extension(file_name: &str) -> Option<String> {
    let base = Path::new(file_name).file_name()?;
    let ext = Path::new(base).extension()?;
    Some(format!(".{}", ext.to_string_lossy()))
}

/// SHA-256 digest of the blob as a lowercase hex string.
fn sha256_hex(data: &[u8]) -> String {
    let digest = Sha256::digest(data);
    let mut hex = String::with_capacity(64);
    for byte in digest {
        hex.push_str(&format!("{byte:02x}"));
    }
    hex
}

// ---------------------------------------------------------------------------
// Atomic switch (§3.2 step 5).
// ---------------------------------------------------------------------------

fn switch_target(path: &Path, mirror: TempDir) -> Result<(), MultifileWriteError> {
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."));

    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() => {
            Err(MultifileWriteError::InvalidPath {
                path: path.to_path_buf(),
                reason: "target must not be a symbolic link".to_owned(),
            })
        }
        Ok(metadata) if metadata.is_dir() => {
            let backup = Builder::new()
                .prefix(".ct-mf-bak-")
                .tempdir_in(parent)
                .map_err(|source| MultifileWriteError::Io {
                    path: path.to_path_buf(),
                    source,
                })?;
            fs::rename(path, backup.path()).map_err(|source| MultifileWriteError::Io {
                path: path.to_path_buf(),
                source,
            })?;
            if let Err(error) = fs::rename(mirror.path(), path) {
                // Best-effort restore of the original directory.
                let _ = fs::rename(backup.path(), path);
                return Err(MultifileWriteError::Io {
                    path: path.to_path_buf(),
                    source: error,
                });
            }
            fs::remove_dir_all(backup.path()).map_err(|source| MultifileWriteError::Io {
                path: path.to_path_buf(),
                source,
            })?;
            Ok(())
        }
        Ok(_) => Err(MultifileWriteError::InvalidPath {
            path: path.to_path_buf(),
            reason: "target is not a directory".to_owned(),
        }),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            fs::rename(mirror.path(), path).map_err(|source| MultifileWriteError::Io {
                path: path.to_path_buf(),
                source,
            })?;
            Ok(())
        }
        Err(error) => Err(MultifileWriteError::Io {
            path: path.to_path_buf(),
            source: error,
        }),
    }
}

fn bool_flag(value: bool) -> &'static str {
    if value { "1" } else { "0" }
}

/// Extract the `col_widths` CSV from the retained snippet's original open tag.
fn extract_col_widths(snippet: &str) -> String {
    let head = snippet
        .find('>')
        .map(|end| &snippet[..end])
        .unwrap_or(snippet);
    let needle = "col_widths=\"";
    let Some(start) = head.find(needle) else {
        return String::new();
    };
    let start = start + needle.len();
    let end = head[start..]
        .find('"')
        .map(|offset| start + offset)
        .unwrap_or(head.len());
    head[start..end].to_owned()
}

/// Verbatim inner content of the retained `<table>` snippet.
fn table_inner(snippet: &str) -> &str {
    let open_end = snippet.find('>').map(|index| index + 1).unwrap_or(0);
    let close_start = snippet.rfind("</table>").unwrap_or(snippet.len());
    &snippet[open_end..close_start]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::multifile::read::load_multifile;
    use ct_core::{Bookmark, Justification, LinkObject, NodeData};

    fn fixture_path(name: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../ct-testkit/fixtures")
            .join(name)
    }

    fn insert(doc: &mut Document, parent: NodeId, id: i64, entry: NodeEntry) {
        let index = doc.tree.children_of(parent).unwrap().len();
        doc.tree
            .insert_child(parent, index, NodeId::new(id), entry)
            .unwrap();
    }

    fn plain_entry(name: impl Into<String>, text: impl Into<String>) -> NodeEntry {
        NodeEntry::new(NodeData::new(name), NodeContent::from_plain_text(text))
    }

    fn hex_digest(data: &[u8]) -> String {
        let digest = Sha256::digest(data);
        let mut hex = String::with_capacity(64);
        for byte in digest {
            hex.push_str(&format!("{byte:02x}"));
        }
        hex
    }

    // M1: multi-level tree roundtrip, read back through the existing loader.
    #[test]
    fn multifile_write_fixture_roundtrip_semantic_equal() {
        let source = load_multifile(fixture_path("test_папка")).expect("load fixture");
        let dir = tempfile::tempdir().expect("tempdir");
        let out = dir.path().join("out");
        save_multifile(&out, &source.document).expect("save multifile");

        let loaded = load_multifile(&out).expect("reload");
        assert_eq!(
            loaded.document.tree.node_ids().count(),
            source.document.tree.node_ids().count()
        );
        assert_eq!(
            loaded.document.tree.preorder(),
            source.document.tree.preorder()
        );
        assert_eq!(loaded.document.bookmarks, source.document.bookmarks);
    }

    // M2: shared non-master node writes only unique_id/master_id in node.xml.
    #[test]
    fn multifile_write_shared_node_xml_and_chain() {
        let mut document = Document::new();
        insert(
            &mut document,
            NodeId::ROOT,
            1,
            plain_entry("master", "master text"),
        );
        let shared = NodeEntry {
            data: NodeData::default(),
            content: NodeContent::default(),
            shared_master_id: Some(NodeId::new(1)),
        };
        insert(&mut document, NodeId::ROOT, 2, shared);

        let dir = tempfile::tempdir().expect("tempdir");
        let out = dir.path().join("shared");
        save_multifile(&out, &document).expect("save");

        let loaded = load_multifile(&out).expect("reload");
        let shared_entry = loaded
            .document
            .tree
            .get(NodeId::new(2))
            .expect("shared entry");
        assert_eq!(shared_entry.shared_master_id, Some(NodeId::new(1)));
        let xml = fs::read_to_string(out.join("2").join(NODE_XML)).expect("read shared xml");
        assert!(xml.contains("unique_id=\"2\""));
        assert!(xml.contains("master_id=\"1\""));
        assert!(!xml.contains("name="));
    }

    // M3: bookmarks are written when non-empty and omitted when empty.
    #[test]
    fn multifile_write_bookmarks_present_and_omitted() {
        let mut document = Document::new();
        insert(&mut document, NodeId::ROOT, 1, plain_entry("a", "one"));
        insert(&mut document, NodeId::ROOT, 2, plain_entry("b", "two"));
        document.bookmarks = vec![
            Bookmark::new(NodeId::new(1), 1),
            Bookmark::new(NodeId::new(2), 2),
        ];

        let dir = tempfile::tempdir().expect("tempdir");
        let out = dir.path().join("with-bookmarks");
        save_multifile(&out, &document).expect("save");
        let loaded = load_multifile(&out).expect("reload");
        assert_eq!(loaded.document.bookmarks, document.bookmarks);
        let bookmarks = fs::read_to_string(out.join(BOOKMARKS_LST)).expect("bookmarks list");
        assert_eq!(bookmarks, "1,2");

        let mut empty_bookmarks = Document::new();
        insert(
            &mut empty_bookmarks,
            NodeId::ROOT,
            1,
            plain_entry("a", "one"),
        );
        let out2 = dir.path().join("without-bookmarks");
        save_multifile(&out2, &empty_bookmarks).expect("save");
        assert!(!out2.join(BOOKMARKS_LST).exists());
    }

    // M4: four persisted anchor kinds render; only PNG/embfile land external blobs.
    #[test]
    fn multifile_write_anchor_kinds_and_blob_placement() {
        let png = b"\x89PNG\r\n\x1a\nfakepng".to_vec();
        let emb = b"embedded bytes".to_vec();
        let mut entry = plain_entry("anchors", "hello world");
        entry.content.anchors = vec![
            AnchoredObject::CodeBox(CodeBox {
                char_offset: 0,
                justification: Justification::Left,
                text: "print(1)".to_owned(),
                syntax: "python".to_owned(),
                width: 200,
                height: 80,
                width_in_pixels: true,
                highlight_brackets: true,
                show_line_numbers: false,
            }),
            AnchoredObject::ImageAnchor(ImageAnchor {
                char_offset: 1,
                justification: Justification::Left,
                anchor_name: "header".to_owned(),
                state: AnchorExpandedState::Collapsed,
            }),
            AnchoredObject::ImageLatex(ImageLatex {
                char_offset: 2,
                justification: Justification::Left,
                latex: "a^2+b^2".to_owned(),
            }),
            AnchoredObject::ImagePng(ImagePng {
                char_offset: 3,
                justification: Justification::Left,
                png: png.clone(),
                link: "webs http://example.com".to_owned(),
            }),
            AnchoredObject::ImageEmbFile(EmbeddedFile {
                char_offset: 4,
                justification: Justification::Left,
                file_name: "note.txt".to_owned(),
                blob: emb.clone(),
                time: 1_700_000_000,
            }),
        ];
        let mut document = Document::new();
        insert(&mut document, NodeId::ROOT, 1, entry);

        let dir = tempfile::tempdir().expect("tempdir");
        let out = dir.path().join("anchors-dir");
        save_multifile(&out, &document).expect("save");

        let node_dir = out.join("1");
        let xml = fs::read_to_string(node_dir.join(NODE_XML)).expect("node xml");
        assert!(xml.contains("<codebox"));
        assert!(xml.contains("anchor=\"header\""));
        assert!(xml.contains("__ct_special.tex"));
        assert!(xml.contains("a^2+b^2"));
        assert!(xml.contains("sha256sum="));
        assert!(xml.contains("filename=\"note.txt\""));

        let png_name = format!("{}.png", hex_digest(&png));
        let emb_name = format!("{}.txt", hex_digest(&emb));
        let png_bytes = fs::read(node_dir.join(&png_name)).expect("png blob");
        let emb_bytes = fs::read(node_dir.join(&emb_name)).expect("emb blob");
        assert_eq!(png_bytes, png);
        assert_eq!(emb_bytes, emb);
        // No anchor/latex blob files are written.
        let files: Vec<String> = fs::read_dir(&node_dir)
            .expect("list node dir")
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(files.len(), 3, "node.xml + two blobs, got {files:?}");
    }

    // M5: empty document and empty node persist and reload.
    #[test]
    fn multifile_write_empty_document_and_node() {
        let document = Document::new();
        let dir = tempfile::tempdir().expect("tempdir");
        let out = dir.path().join("empty");
        save_multifile(&out, &document).expect("save empty");
        let loaded = load_multifile(&out).expect("reload");
        assert!(loaded.document.tree.is_empty());

        let mut one = Document::new();
        insert(&mut one, NodeId::ROOT, 1, plain_entry("leaf", ""));
        let out2 = dir.path().join("one");
        save_multifile(&out2, &one).expect("save single empty node");
        let loaded2 = load_multifile(&out2).expect("reload");
        assert_eq!(loaded2.document.tree.preorder(), vec![NodeId::new(1)]);
    }

    // M6: blob name is sha256 hex + extension; blobs are per-node, no cross-node dedup.
    #[test]
    fn multifile_write_blob_naming_and_per_node_storage() {
        let shared_blob = b"same blob bytes".to_vec();
        let mut node_a = plain_entry("a", "aaa");
        node_a.content.anchors = vec![AnchoredObject::ImagePng(ImagePng {
            char_offset: 0,
            justification: Justification::Left,
            png: shared_blob.clone(),
            link: String::new(),
        })];
        let mut node_b = plain_entry("b", "bbb");
        node_b.content.anchors = vec![AnchoredObject::ImagePng(ImagePng {
            char_offset: 0,
            justification: Justification::Left,
            png: shared_blob.clone(),
            link: String::new(),
        })];
        let mut document = Document::new();
        insert(&mut document, NodeId::ROOT, 1, node_a);
        insert(&mut document, NodeId::ROOT, 2, node_b);

        let dir = tempfile::tempdir().expect("tempdir");
        let out = dir.path().join("blobs");
        save_multifile(&out, &document).expect("save");

        let name = format!("{}.png", hex_digest(&shared_blob));
        assert!(out.join("1").join(&name).is_file());
        assert!(out.join("2").join(&name).is_file());
    }

    // M7: extension boundary: last dot suffix, no extension, Unicode name preserved.
    #[test]
    fn multifile_write_embfile_extension_boundary() {
        let mut document = Document::new();
        let mut entry = plain_entry("ext", "text");
        entry.content.anchors = vec![
            AnchoredObject::ImageEmbFile(EmbeddedFile {
                char_offset: 0,
                justification: Justification::Left,
                file_name: "archive.tar.gz".to_owned(),
                blob: b"gz".to_vec(),
                time: 0,
            }),
            AnchoredObject::ImageEmbFile(EmbeddedFile {
                char_offset: 1,
                justification: Justification::Left,
                file_name: "README".to_owned(),
                blob: b"readme".to_vec(),
                time: 0,
            }),
            AnchoredObject::ImageEmbFile(EmbeddedFile {
                char_offset: 2,
                justification: Justification::Left,
                file_name: "файл.тхт".to_owned(),
                blob: b"unicode".to_vec(),
                time: 0,
            }),
        ];
        insert(&mut document, NodeId::ROOT, 1, entry);

        let dir = tempfile::tempdir().expect("tempdir");
        let out = dir.path().join("ext");
        save_multifile(&out, &document).expect("save");
        let node_dir = out.join("1");
        let gz_name = format!("{}.gz", hex_digest(b"gz"));
        let bare_name = hex_digest(b"readme");
        let uni_name = format!("{}.тхт", hex_digest(b"unicode"));
        assert!(node_dir.join(gz_name).is_file());
        assert!(node_dir.join(bare_name).is_file());
        assert!(node_dir.join(uni_name).is_file());
        let xml = fs::read_to_string(node_dir.join(NODE_XML)).expect("xml");
        assert!(xml.contains("filename=\"archive.tar.gz\""));
        assert!(xml.contains("filename=\"README\""));
        assert!(xml.contains("filename=\"файл.тхт\""));
    }

    // M8: malicious file_name never enters the on-disk blob path.
    #[test]
    fn multifile_write_blob_path_is_safe_from_file_name() {
        let mut entry = plain_entry("evil", "x");
        entry.content.anchors = vec![AnchoredObject::ImageEmbFile(EmbeddedFile {
            char_offset: 0,
            justification: Justification::Left,
            file_name: "../../etc/passwd".to_owned(),
            blob: b"secret".to_vec(),
            time: 0,
        })];
        let mut document = Document::new();
        insert(&mut document, NodeId::ROOT, 1, entry);

        let dir = tempfile::tempdir().expect("tempdir");
        let out = dir.path().join("evil");
        save_multifile(&out, &document).expect("save");
        let node_dir = out.join("1");
        let files: Vec<String> = fs::read_dir(&node_dir)
            .expect("list")
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(files.len(), 2, "node.xml + one blob, got {files:?}");
        for name in &files {
            assert!(!name.contains(".."));
        }
    }

    // M9: existing target directory is replaced atomically.
    #[test]
    fn multifile_write_replaces_existing_target_dir() {
        let dir = tempfile::tempdir().expect("tempdir");
        let out = dir.path().join("target");
        fs::create_dir_all(&out).expect("old dir");
        fs::write(out.join("stale.txt"), b"stale").expect("old file");

        let mut document = Document::new();
        insert(&mut document, NodeId::ROOT, 1, plain_entry("new", "fresh"));
        save_multifile(&out, &document).expect("save over target");

        assert!(!out.join("stale.txt").exists());
        assert!(out.join("1").join(NODE_XML).is_file());
        let loaded = load_multifile(&out).expect("reload");
        assert_eq!(loaded.document.tree.preorder(), vec![NodeId::new(1)]);
    }

    // M10: no mirror/backup residue after success; failed save leaves no residue.
    #[test]
    fn multifile_write_no_temp_residue_on_success_and_failure() {
        let dir = tempfile::tempdir().expect("tempdir");
        let mut document = Document::new();
        insert(&mut document, NodeId::ROOT, 1, plain_entry("ok", "one"));
        let out = dir.path().join("ok");
        save_multifile(&out, &document).expect("save");

        let siblings: Vec<String> = fs::read_dir(dir.path())
            .expect("list parent")
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(siblings, vec!["ok".to_owned()]);

        // Invalid document: validation fails before mirror assembly touches the target.
        let mut bad = Document::new();
        let shared = NodeEntry {
            data: NodeData::default(),
            content: NodeContent::default(),
            shared_master_id: Some(NodeId::new(999)),
        };
        insert(&mut bad, NodeId::ROOT, 2, shared);
        let out2 = dir.path().join("bad");
        let error = save_multifile(&out2, &bad).expect_err("missing master fails");
        assert!(matches!(error, MultifileWriteError::MissingMaster { .. }));
        let siblings: Vec<String> = fs::read_dir(dir.path())
            .expect("list parent")
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(siblings, vec!["ok".to_owned()]);
    }

    // M11: validation error matrix.
    #[test]
    fn multifile_write_rejects_missing_master() {
        let mut document = Document::new();
        let shared = NodeEntry {
            data: NodeData::default(),
            content: NodeContent::default(),
            shared_master_id: Some(NodeId::new(999)),
        };
        insert(&mut document, NodeId::ROOT, 2, shared);
        let dir = tempfile::tempdir().expect("tempdir");
        let error = save_multifile(dir.path().join("x"), &document).expect_err("missing master");
        assert!(matches!(
            error,
            MultifileWriteError::MissingMaster {
                node_id: 2,
                master_id: 999
            }
        ));
    }

    #[test]
    fn multifile_write_rejects_shared_cycle() {
        let mut document = Document::new();
        let a = NodeEntry {
            data: NodeData::default(),
            content: NodeContent::default(),
            shared_master_id: Some(NodeId::new(2)),
        };
        let b = NodeEntry {
            data: NodeData::default(),
            content: NodeContent::default(),
            shared_master_id: Some(NodeId::new(1)),
        };
        insert(&mut document, NodeId::ROOT, 1, a);
        insert(&mut document, NodeId::ROOT, 2, b);
        let dir = tempfile::tempdir().expect("tempdir");
        let error = save_multifile(dir.path().join("x"), &document).expect_err("cycle");
        assert!(matches!(error, MultifileWriteError::SharedMasterCycle(1)));
    }

    #[test]
    fn multifile_write_rejects_invalid_anchor_offset() {
        let mut entry = plain_entry("off", "hi");
        entry.content.anchors = vec![AnchoredObject::ImageAnchor(ImageAnchor {
            char_offset: 99,
            justification: Justification::Left,
            anchor_name: "h".to_owned(),
            state: AnchorExpandedState::default(),
        })];
        let mut document = Document::new();
        insert(&mut document, NodeId::ROOT, 1, entry);
        let dir = tempfile::tempdir().expect("tempdir");
        let error = save_multifile(dir.path().join("x"), &document).expect_err("offset");
        assert!(matches!(
            error,
            MultifileWriteError::InvalidAnchorOffset {
                node_id: 1,
                offset: 99,
                text_len: 2
            }
        ));
    }

    #[test]
    fn multifile_write_rejects_invalid_table() {
        let mut entry = plain_entry("table", "hi");
        entry.content.anchors = vec![AnchoredObject::TableHeavy(Table {
            char_offset: 0,
            justification: Justification::Left,
            text: "<table></table>".to_owned(),
            col_min: 40,
            col_max: 105,
        })];
        let mut document = Document::new();
        insert(&mut document, NodeId::ROOT, 1, entry);
        let dir = tempfile::tempdir().expect("tempdir");
        let error = save_multifile(dir.path().join("x"), &document).expect_err("table");
        assert!(matches!(error, MultifileWriteError::InvalidTable { .. }));
    }

    #[test]
    fn multifile_write_rejects_transient_link() {
        let mut entry = plain_entry("link", "hi");
        entry.content.anchors = vec![AnchoredObject::Link(LinkObject {
            char_offset: 0,
            justification: Justification::Left,
            target: "node 1".to_owned(),
        })];
        let mut document = Document::new();
        insert(&mut document, NodeId::ROOT, 1, entry);
        let dir = tempfile::tempdir().expect("tempdir");
        let error = save_multifile(dir.path().join("x"), &document).expect_err("link");
        assert!(matches!(error, MultifileWriteError::Unsupported(_)));
    }

    #[test]
    fn multifile_write_rejects_control_character() {
        let mut document = Document::new();
        insert(
            &mut document,
            NodeId::ROOT,
            1,
            plain_entry("bad\u{0001}", "hi"),
        );
        let dir = tempfile::tempdir().expect("tempdir");
        let error = save_multifile(dir.path().join("x"), &document).expect_err("control");
        assert!(matches!(
            error,
            MultifileWriteError::InvalidControlChar {
                node_id: 1,
                codepoint: 1
            }
        ));
    }

    #[test]
    fn multifile_write_rejects_missing_parent_and_regular_file_target() {
        let document = Document::new();
        let error = save_multifile("/nonexistent/ct-t23/out", &document).expect_err("parent");
        assert!(matches!(error, MultifileWriteError::InvalidPath { .. }));

        let dir = tempfile::tempdir().expect("tempdir");
        let file = dir.path().join("regular");
        fs::write(&file, b"not a dir").expect("regular file");
        let error = save_multifile(&file, &document).expect_err("regular target");
        assert!(matches!(error, MultifileWriteError::InvalidPath { .. }));
    }

    #[test]
    fn multifile_write_empty_blob_writes_empty_file() {
        let mut entry = plain_entry("emptyblob", "x");
        entry.content.anchors = vec![AnchoredObject::ImageEmbFile(EmbeddedFile {
            char_offset: 0,
            justification: Justification::Left,
            file_name: "empty.bin".to_owned(),
            blob: Vec::new(),
            time: 0,
        })];
        let mut document = Document::new();
        insert(&mut document, NodeId::ROOT, 1, entry);
        let dir = tempfile::tempdir().expect("tempdir");
        let out = dir.path().join("empty-blob");
        save_multifile(&out, &document).expect("save");
        let node_dir = out.join("1");
        let name = format!("{}.bin", hex_digest(b""));
        let bytes = fs::read(node_dir.join(&name)).expect("empty blob file");
        assert!(bytes.is_empty());
    }
}

//! Transactional atomic writer for CherryTree `.ctb` SQLite documents.
//!
//! The public entry point is [`save_ctb`], which serializes a
//! [`ct_core::Document`] into a fresh six-table SQLite database and replaces
//! the target file atomically. All rows are written into a temporary file in
//! the same directory inside an explicit `BEGIN IMMEDIATE` transaction; after
//! commit, fsync and an atomic rename the pre-existing target (if any) keeps
//! its original bytes on any failure.
//!
//! The physical schema and field mappings are frozen by
//! `docs/rust/spec/ctb-write.md`; this module never touches the read-only
//! loader in [`super::read`].

use std::io;
use std::path::Path;

use ct_core::{
    AnchorExpandedState, AnchoredObject, CodeBox, Document, EmbeddedFile, ImageAnchor, ImageLatex,
    ImagePng, NodeContent, NodeData, NodeId, Table,
};
use ct_format::{FormatError, render_node_markup};
use rusqlite::Connection;
use thiserror::Error;

/// Errors raised while writing a `.ctb` document.
#[derive(Debug, Error)]
pub enum CtbWriteError {
    /// Filesystem / path failure: parent directory missing or not a directory,
    /// permission denied, rename/sync failure, IO failure on the temp file.
    #[error("ctb io error: {0}")]
    Io(#[from] io::Error),

    /// SQLite open / DDL / bind / step / commit failure.
    #[error("ctb sqlite error: {0}")]
    Sqlite(#[from] rusqlite::Error),

    /// Rich-text markup produced while recovering/serializing the node
    /// content failed (reachable only through the markup construction path).
    #[error("ctb markup error: {0}")]
    Markup(#[from] FormatError),

    /// The in-memory document cannot be persisted: dangling shared master,
    /// anchor offset outside the node text, unsupported model field, or an
    /// inconsistent tree invariant that cannot be serialized.
    #[error("invalid document: {0}")]
    InvalidDocument(String),

    /// Error propagated from `ct-core` tree / model operations.
    #[error("ctb core model error: {0}")]
    Core(#[from] ct_core::CoreError),
}

/// Six-table DDL, column names, types and order verbatim from the upstream
/// `TABLE_*_CREATE` statements (ctb-write.md §2).
const DDL_STATEMENTS: [&str; 6] = [
    "CREATE TABLE node (node_id INTEGER UNIQUE, name TEXT, txt TEXT, syntax TEXT, tags TEXT, is_ro INTEGER, is_richtxt INTEGER, has_codebox INTEGER, has_table INTEGER, has_image INTEGER, level INTEGER, ts_creation INTEGER, ts_lastsave INTEGER)",
    "CREATE TABLE codebox (node_id INTEGER, offset INTEGER, justification TEXT, txt TEXT, syntax TEXT, width INTEGER, height INTEGER, is_width_pix INTEGER, do_highl_bra INTEGER, do_show_linenum INTEGER)",
    "CREATE TABLE grid (node_id INTEGER, offset INTEGER, justification TEXT, txt TEXT, col_min INTEGER, col_max INTEGER)",
    "CREATE TABLE image (node_id INTEGER, offset INTEGER, justification TEXT, anchor TEXT, png BLOB, filename TEXT, link TEXT, time INTEGER)",
    "CREATE TABLE children (node_id INTEGER UNIQUE, father_id INTEGER, sequence INTEGER, master_id INTEGER)",
    "CREATE TABLE bookmark (node_id INTEGER UNIQUE, sequence INTEGER)",
];

const NODE_INSERT: &str = "INSERT INTO node VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?)";
const CODEBOX_INSERT: &str = "INSERT INTO codebox VALUES(?,?,?,?,?,?,?,?,?,?)";
const GRID_INSERT: &str = "INSERT INTO grid VALUES(?,?,?,?,?,?)";
const IMAGE_INSERT: &str = "INSERT INTO image VALUES(?,?,?,?,?,?,?,?)";
const CHILDREN_INSERT: &str =
    "INSERT INTO children (node_id, father_id, sequence, master_id) VALUES(?,?,?,?)";
const BOOKMARK_INSERT: &str = "INSERT INTO bookmark VALUES(?,?)";

/// Persist the given [`Document`] as a single-file `.ctb` SQLite document.
///
/// The target is replaced atomically: all rows are written into a temporary
/// file in the same directory, committed and synchronized, then renamed over
/// `path`. A failure leaves any pre-existing target file byte-identical.
pub fn save_ctb(path: impl AsRef<Path>, document: &Document) -> Result<(), CtbWriteError> {
    let path = path.as_ref();

    let parent = match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.to_path_buf(),
        _ => std::env::current_dir()?,
    };
    if !parent.is_dir() {
        return Err(CtbWriteError::Io(io::Error::new(
            io::ErrorKind::NotFound,
            format!("parent directory does not exist or is not a directory: {parent:?}"),
        )));
    }

    let temp = tempfile::NamedTempFile::new_in(&parent)?;
    let temp_path = temp.path().to_path_buf();

    let write_result = write_document_to_temp(&temp_path, document);

    if write_result.is_err() {
        drop_temp_artifacts(&temp_path);
        return write_result;
    }

    // Close the connection implicitly when `write_document_to_temp` returns;
    // sync the temporary file before the atomic rename.
    let sync_file = std::fs::File::open(&temp_path)?;
    if let Err(err) = sync_file.sync_all() {
        drop_temp_artifacts(&temp_path);
        return Err(CtbWriteError::Io(err));
    }
    drop(sync_file);

    // Persist the temporary file over the target (same-directory rename is atomic
    // on Linux). `NamedTempFile` drops its own handle afterward; the renamed
    // path survives because the cleanup below targets the original temp name.
    if let Err(err) = std::fs::rename(&temp_path, path) {
        drop_temp_artifacts(&temp_path);
        return Err(CtbWriteError::Io(err));
    }
    let _ = tempfile::NamedTempFile::into_temp_path(temp);

    Ok(())
}

/// Open the temporary database, build the six tables and write every row inside
/// an explicit transaction. Does not perform rename/cleanup itself.
pub(crate) fn write_ctb_tables(
    conn: &Connection,
    document: &Document,
) -> Result<(), CtbWriteError> {
    for ddl in DDL_STATEMENTS {
        conn.execute_batch(ddl)?;
    }

    validate_document(document)?;

    let preorder = document.tree.preorder();

    let mut children_stmt = conn.prepare(CHILDREN_INSERT)?;
    let mut node_stmt = conn.prepare(NODE_INSERT)?;
    let mut codebox_stmt = conn.prepare(CODEBOX_INSERT)?;
    let mut grid_stmt = conn.prepare(GRID_INSERT)?;
    let mut image_stmt = conn.prepare(IMAGE_INSERT)?;
    let mut bookmark_stmt = conn.prepare(BOOKMARK_INSERT)?;

    for node_id in &preorder {
        let entry = document.tree.get(*node_id).ok_or_else(|| {
            CtbWriteError::InvalidDocument(format!("node {node_id} not found in tree"))
        })?;

        let father_id = match document.tree.parent_of(*node_id)? {
            parent if parent.is_root() => 0,
            parent => parent.raw(),
        };
        let sequence = document.tree.sequence_of(*node_id)?;
        let master_id = entry.shared_master_id.map(NodeId::raw).unwrap_or(0);

        children_stmt.execute(rusqlite::params![
            node_id.raw(),
            father_id,
            sequence,
            master_id
        ])?;

        // Shared non-master nodes carry no node row and no anchor rows.
        if entry.shared_master_id.is_some() {
            continue;
        }

        let content = &entry.content;
        let txt = node_text(&entry.data, content);

        let is_ro = entry.data.is_ro_bits().bits() as i64;
        let is_richtxt = entry.data.is_richtxt_bits().bits() as i64;
        let level = entry.data.level_bits().bits() as i64;

        node_stmt.execute(rusqlite::params![
            node_id.raw(),
            entry.data.name,
            txt,
            entry.data.syntax,
            entry.data.tags,
            is_ro,
            is_richtxt,
            i64::from(content.has_codebox()),
            i64::from(content.has_table()),
            i64::from(content.has_image()),
            level,
            entry.data.ts_creation,
            entry.data.ts_last_save,
        ])?;

        write_anchors(
            &mut codebox_stmt,
            &mut grid_stmt,
            &mut image_stmt,
            *node_id,
            content,
        )?;
    }

    for (index, bookmark) in document.bookmarks.iter().enumerate() {
        bookmark_stmt.execute(rusqlite::params![
            bookmark.node_id.raw(),
            i64::try_from(index + 1).map_err(|_| {
                CtbWriteError::InvalidDocument("bookmark sequence overflow".to_owned())
            })?
        ])?;
    }

    Ok(())
}

/// Open the temp file, run the transaction and commit/rollback.
fn write_document_to_temp(temp_path: &Path, document: &Document) -> Result<(), CtbWriteError> {
    let conn = Connection::open(temp_path)?;

    conn.execute_batch("BEGIN IMMEDIATE")?;
    let write_result = write_ctb_tables(&conn, document);
    match write_result {
        Ok(()) => {
            conn.execute_batch("COMMIT")?;
            Ok(())
        }
        Err(err) => {
            let _ = conn.execute_batch("ROLLBACK");
            Err(err)
        }
    }
}

/// Validate tree invariants that cannot be represented by the core model:
/// positive node ids, reachable shared masters and in-range anchor offsets.
fn validate_document(document: &Document) -> Result<(), CtbWriteError> {
    for (node_id, entry) in document.tree.nodes() {
        if node_id.raw() <= 0 {
            return Err(CtbWriteError::InvalidDocument(format!(
                "node id {} must be positive",
                node_id.raw()
            )));
        }
        if let Some(master) = entry.shared_master_id
            && !document.tree.contains(master)
        {
            return Err(CtbWriteError::InvalidDocument(format!(
                "dangling shared master {master} referenced by node {node_id}"
            )));
        }
        validate_anchors(node_id, &entry.content)?;
    }
    Ok(())
}

/// Inverse-transform a node's persisted anchors into GTK buffer raw offsets.
///
/// Anchors are sorted by the §5.1 key: normalized offset ASC, table priority
/// (`codebox = 0`, `grid = 1`, `image = 2`), then stable model order; for the
/// 0-based enumeration `k`, `R_k = O_k + k`. The returned vector aligns with
/// the sorted sequence. Exposed as a pure helper for unit tests (ctb-write.md
/// §1.2).
#[allow(dead_code)]
pub(crate) fn inverse_anchor_offsets(anchors: &[AnchoredObject]) -> Vec<i64> {
    let mut indexed: Vec<(usize, &AnchoredObject)> = anchors.iter().enumerate().collect();
    indexed.sort_by(|(left_index, left), (right_index, right)| {
        left.char_offset()
            .cmp(&right.char_offset())
            .then(table_priority(left).cmp(&table_priority(right)))
            .then(left_index.cmp(right_index))
    });
    indexed
        .iter()
        .enumerate()
        .map(|(k, (_, anchor))| {
            let normalized = i64::try_from(anchor.char_offset()).unwrap_or(i64::MAX);
            normalized + i64::try_from(k).unwrap_or(i64::MAX)
        })
        .collect()
}

/// Table priority used for the offset inverse-transform tie-break:
/// codebox = 0, grid = 1, image = 2 (ctb-write.md §5.1).
fn table_priority(anchor: &AnchoredObject) -> u8 {
    match anchor {
        AnchoredObject::CodeBox(_) => 0,
        AnchoredObject::TableHeavy(_) | AnchoredObject::TableLight(_) => 1,
        _ => 2,
    }
}

/// Persisted anchors of a node, in stored model order. `Link` is transient and
/// is never persisted (ctb-write.md §5.4).
fn persisted_anchors(content: &NodeContent) -> Vec<&AnchoredObject> {
    content
        .anchors
        .iter()
        .filter(|anchor| anchor.is_persisted())
        .collect()
}

/// Inverse-transform the normalized anchors of one node into GTK buffer raw
/// offsets. The returned pairs are ordered by the §5.1 sort key: normalized
/// offset ASC, then table priority (codebox → grid → image), then stable model
/// order; `R_k = O_k + k` for 0-based enumeration `k`.
fn plan_anchors(
    node_id: NodeId,
    content: &NodeContent,
) -> Result<Vec<(&AnchoredObject, i64)>, CtbWriteError> {
    let text_len = content.char_len();
    let mut indexed: Vec<(usize, &AnchoredObject)> =
        persisted_anchors(content).into_iter().enumerate().collect();

    indexed.sort_by(|(left_index, left), (right_index, right)| {
        left.char_offset()
            .cmp(&right.char_offset())
            .then(table_priority(left).cmp(&table_priority(right)))
            .then(left_index.cmp(right_index))
    });

    let mut planned = Vec::with_capacity(indexed.len());
    for (k, (_, anchor)) in indexed.iter().enumerate() {
        let normalized = anchor.char_offset();
        if normalized > text_len {
            return Err(CtbWriteError::InvalidDocument(format!(
                "invalid anchor offset {normalized} for node {node_id} (text length {text_len} scalars)"
            )));
        }
        let normalized_i64 = i64::try_from(normalized).map_err(|_| {
            CtbWriteError::InvalidDocument(format!("anchor offset overflow for node {node_id}"))
        })?;
        let k_i64 = i64::try_from(k).map_err(|_| {
            CtbWriteError::InvalidDocument(format!(
                "anchor enumeration overflow for node {node_id}"
            ))
        })?;
        let raw_offset = normalized_i64 + k_i64;
        planned.push((*anchor, raw_offset));
    }
    Ok(planned)
}

fn validate_anchors(node_id: NodeId, content: &NodeContent) -> Result<(), CtbWriteError> {
    plan_anchors(node_id, content)?;
    Ok(())
}

fn write_anchors(
    codebox_stmt: &mut rusqlite::Statement,
    grid_stmt: &mut rusqlite::Statement,
    image_stmt: &mut rusqlite::Statement,
    node_id: NodeId,
    content: &NodeContent,
) -> Result<(), CtbWriteError> {
    for (anchor, raw_offset) in plan_anchors(node_id, content)? {
        match anchor {
            AnchoredObject::CodeBox(box_code) => {
                write_codebox(codebox_stmt, node_id, raw_offset, box_code)?;
            }
            AnchoredObject::TableHeavy(table) | AnchoredObject::TableLight(table) => {
                write_grid(grid_stmt, node_id, raw_offset, table)?;
            }
            AnchoredObject::ImagePng(png) => {
                write_image_png(image_stmt, node_id, raw_offset, png)?;
            }
            AnchoredObject::ImageAnchor(anchor) => {
                write_image_anchor(image_stmt, node_id, raw_offset, anchor)?;
            }
            AnchoredObject::ImageLatex(latex) => {
                write_image_latex(image_stmt, node_id, raw_offset, latex)?;
            }
            AnchoredObject::ImageEmbFile(file) => {
                write_image_emb_file(image_stmt, node_id, raw_offset, file)?;
            }
            AnchoredObject::Link(_) => {
                // Transient link view: not persisted.
            }
        }
    }
    Ok(())
}

fn write_codebox(
    stmt: &mut rusqlite::Statement,
    node_id: NodeId,
    offset: i64,
    codebox: &CodeBox,
) -> Result<(), CtbWriteError> {
    stmt.execute(rusqlite::params![
        node_id.raw(),
        offset,
        codebox.justification.as_str(),
        codebox.text,
        codebox.syntax,
        i64::from(codebox.width),
        i64::from(codebox.height),
        i64::from(codebox.width_in_pixels),
        i64::from(codebox.highlight_brackets),
        i64::from(codebox.show_line_numbers),
    ])?;
    Ok(())
}

fn write_grid(
    stmt: &mut rusqlite::Statement,
    node_id: NodeId,
    offset: i64,
    table: &Table,
) -> Result<(), CtbWriteError> {
    stmt.execute(rusqlite::params![
        node_id.raw(),
        offset,
        table.justification.as_str(),
        table.text,
        i64::from(table.col_min),
        i64::from(table.col_max),
    ])?;
    Ok(())
}

fn write_image_png(
    stmt: &mut rusqlite::Statement,
    node_id: NodeId,
    offset: i64,
    png: &ImagePng,
) -> Result<(), CtbWriteError> {
    stmt.execute(rusqlite::params![
        node_id.raw(),
        offset,
        png.justification.as_str(),
        "",
        png.png.as_slice(),
        "",
        png.link,
        0,
    ])?;
    Ok(())
}

fn write_image_anchor(
    stmt: &mut rusqlite::Statement,
    node_id: NodeId,
    offset: i64,
    anchor: &ImageAnchor,
) -> Result<(), CtbWriteError> {
    let link = match anchor.state {
        AnchorExpandedState::Collapsed => "state:coll",
        _ => "",
    };
    stmt.execute(rusqlite::params![
        node_id.raw(),
        offset,
        anchor.justification.as_str(),
        anchor.anchor_name,
        &[] as &[u8],
        "",
        link,
        0,
    ])?;
    Ok(())
}

fn write_image_latex(
    stmt: &mut rusqlite::Statement,
    node_id: NodeId,
    offset: i64,
    latex: &ImageLatex,
) -> Result<(), CtbWriteError> {
    stmt.execute(rusqlite::params![
        node_id.raw(),
        offset,
        latex.justification.as_str(),
        "",
        latex.latex.as_bytes(),
        "__ct_special.tex",
        "",
        0,
    ])?;
    Ok(())
}

fn write_image_emb_file(
    stmt: &mut rusqlite::Statement,
    node_id: NodeId,
    offset: i64,
    file: &EmbeddedFile,
) -> Result<(), CtbWriteError> {
    stmt.execute(rusqlite::params![
        node_id.raw(),
        offset,
        file.justification.as_str(),
        "",
        file.blob.as_slice(),
        file.file_name,
        "",
        file.time,
    ])?;
    Ok(())
}

/// Serialize one node's `node.txt`.
///
/// Rich-text nodes are rendered through `render_node_markup`; plain-text nodes
/// keep their concatenated plain text. The carried IR is always the normalized
/// core model; the writer no longer guesses at a reader placeholder markup.
fn node_text(data: &NodeData, content: &NodeContent) -> String {
    if !data.is_rich_text() {
        return content.plain_text();
    }
    render_node_markup(content)
}

/// Remove the temporary database and any SQLite journal/WAL/SHM sidecars.
fn drop_temp_artifacts(temp_path: &Path) {
    let _ = std::fs::remove_file(temp_path);
    for suffix in ["-journal", "-wal", "-shm"] {
        let sidecar = format!("{}{suffix}", temp_path.display());
        let _ = std::fs::remove_file(sidecar);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ctb::read::load_ctb;
    use ct_core::{
        AnchorExpandedState, AnchoredObject, Block, Bookmark, CodeBox, EmbeddedFile, ImageAnchor,
        ImageLatex, ImagePng, Justification, NodeContent, NodeData, NodeId, RICH_TEXT_SYNTAX,
        SpanStyle, StorageKind, Table, TextSpan, Weight,
    };
    use rusqlite::Connection;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_ID: AtomicU64 = AtomicU64::new(0);

    fn fixture(name: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../ct-testkit/fixtures")
            .join(name)
    }

    struct TempCtb {
        path: PathBuf,
    }

    impl Drop for TempCtb {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.path);
            for suffix in ["-journal", "-wal", "-shm"] {
                let sidecar = format!("{}{suffix}", self.path.display());
                let _ = std::fs::remove_file(sidecar);
            }
        }
    }

    fn save_temp(document: &Document) -> TempCtb {
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("ct-storage-t21-{}-{id}.ctb", std::process::id()));
        let _ = std::fs::remove_file(&path);
        save_ctb(&path, document).expect("save ctb round-trip");
        TempCtb { path }
    }

    fn open_conn(path: &Path) -> Connection {
        Connection::open(path).expect("open saved database")
    }

    fn row_count(conn: &Connection, table: &str) -> i64 {
        conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| {
            row.get(0)
        })
        .expect("count rows")
    }

    fn columns(conn: &Connection, table: &str) -> Vec<String> {
        let mut stmt = conn
            .prepare(&format!(
                "SELECT name FROM pragma_table_info('{table}') ORDER BY cid"
            ))
            .expect("prepare pragma");
        stmt.query_map([], |row| row.get::<_, String>(0))
            .expect("map columns")
            .collect::<Result<Vec<_>, _>>()
            .expect("collect columns")
    }

    fn new_plain_doc(name: &str, text: &str) -> Document {
        let mut doc = Document::new();
        let data = NodeData::new(name);
        let content = NodeContent::from_plain_text(text);
        doc.create_node(NodeId::ROOT, data, content)
            .expect("create root child");
        doc
    }

    fn anchor_kind(anchor: &AnchoredObject) -> ct_core::AnchorKind {
        anchor.kind()
    }

    // ---- A1: full fixture round-trip -------------------------------------

    #[test]
    fn ctb_write_fixture_document_roundtrip() {
        let loaded = load_ctb(&fixture("test_документ.ctb")).expect("fixture loads");
        let tmp = save_temp(&loaded.document);
        let reloaded = load_ctb(&tmp.path).expect("saved db reloads");

        assert_eq!(loaded.document.tree.len(), reloaded.document.tree.len());
        let orig_order: Vec<_> = loaded.document.tree.preorder();
        let back_order: Vec<_> = reloaded.document.tree.preorder();
        assert_eq!(orig_order, back_order);

        for id in &orig_order {
            let orig = loaded.document.node(*id).unwrap();
            let back = reloaded.document.node(*id).unwrap();
            assert_eq!(orig.data.name, back.data.name, "node {id} name");
            assert_eq!(orig.data.syntax, back.data.syntax, "node {id} syntax");
            assert_eq!(orig.data.tags, back.data.tags, "node {id} tags");
            assert_eq!(
                orig.data.ts_creation, back.data.ts_creation,
                "node {id} creation ts"
            );
            assert_eq!(
                orig.data.ts_last_save, back.data.ts_last_save,
                "node {id} last-save ts"
            );
            assert_eq!(orig.content.blocks, back.content.blocks, "node {id} blocks");
            assert_eq!(
                orig.content.plain_text(),
                back.content.plain_text(),
                "node {id} plain text"
            );
            assert_eq!(orig.content.anchors.len(), back.content.anchors.len());
            for (o, b) in orig.content.anchors.iter().zip(&back.content.anchors) {
                assert_eq!(anchor_kind(o), anchor_kind(b), "node {id} anchor kind");
                assert_eq!(o.char_offset(), b.char_offset(), "node {id} offset");
            }
        }

        // Bookmarks: (node_id, sequence) preserved.
        let orig_bookmarks: Vec<_> = loaded
            .document
            .bookmarks
            .iter()
            .map(|b| (b.node_id.raw(), b.sequence))
            .collect();
        let back_bookmarks: Vec<_> = reloaded
            .document
            .bookmarks
            .iter()
            .map(|b| (b.node_id.raw(), b.sequence))
            .collect();
        assert_eq!(orig_bookmarks, back_bookmarks);

        // Shared node 10: master 5; no node row, no anchor rows.
        let shared = loaded.document.node(NodeId::new(10)).unwrap();
        assert_eq!(shared.shared_master_id, Some(NodeId::new(5)));
        let back_shared = reloaded.document.node(NodeId::new(10)).unwrap();
        assert_eq!(back_shared.shared_master_id, Some(NodeId::new(5)));

        let conn = open_conn(&tmp.path);
        let shared_node_rows: i64 = conn
            .query_row("SELECT COUNT(*) FROM node WHERE node_id = 10", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(shared_node_rows, 0);
        let shared_child: i64 = conn
            .query_row(
                "SELECT master_id FROM children WHERE node_id = 10",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(shared_child, 5);
        for table in ["codebox", "grid", "image"] {
            let rows: i64 = conn
                .query_row(
                    &format!("SELECT COUNT(*) FROM {table} WHERE node_id = 10"),
                    [],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(rows, 0, "shared node must not carry {table} rows");
        }

        // node5 seven anchors: kinds and raw offsets match the fixture.
        let node5 = reloaded.document.node(NodeId::new(5)).unwrap();
        let kinds: Vec<_> = node5.content.anchors.iter().map(anchor_kind).collect();
        assert_eq!(
            kinds,
            vec![
                ct_core::AnchorKind::CodeBox,
                ct_core::AnchorKind::ImageAnchor,
                ct_core::AnchorKind::TableHeavy,
                ct_core::AnchorKind::TableLight,
                ct_core::AnchorKind::ImagePng,
                ct_core::AnchorKind::ImageEmbFile,
                ct_core::AnchorKind::ImageLatex,
            ]
        );
        let raw_offsets: Vec<i64> = conn
            .prepare(
                "SELECT offset FROM codebox WHERE node_id = 5 UNION ALL \
                 SELECT offset FROM grid WHERE node_id = 5 UNION ALL \
                 SELECT offset FROM image WHERE node_id = 5 ORDER BY offset",
            )
            .expect("prepare offsets")
            .query_map([], |row| row.get::<_, i64>(0))
            .expect("map")
            .collect::<Result<Vec<_>, _>>()
            .expect("collect");
        assert_eq!(raw_offsets, vec![28, 39, 49, 51, 61, 79, 98]);
    }

    // ---- A2: legacy mimetype fixture round-trip -------------------------

    #[test]
    fn ctb_write_fixture_legacy_mimetype_roundtrip() {
        let loaded = load_ctb(&fixture("mimetype_ctb.ctb")).expect("legacy fixture loads");
        let tmp = save_temp(&loaded.document);
        let reloaded = load_ctb(&tmp.path).expect("saved db reloads");

        assert_eq!(loaded.document.tree.len(), reloaded.document.tree.len());

        let conn = open_conn(&tmp.path);
        // Fresh database uses the current schema: four children columns and an
        // INTEGER image.time column.
        assert_eq!(
            columns(&conn, "children"),
            vec!["node_id", "father_id", "sequence", "master_id"]
        );
        let image_cols = columns(&conn, "image");
        assert!(image_cols.contains(&"time".to_string()));
        assert_eq!(row_count(&conn, "bookmark"), 2);

        // Embedded file anchor and its time survive the round-trip.
        let emb: (String, i64) = conn
            .query_row(
                "SELECT filename, time FROM image WHERE filename != '' AND filename != '__ct_special.tex'",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .expect("embfile row");
        assert_eq!(emb.0, "йцукенгшщз.txt");
        assert_eq!(emb.1, 1565442560);
    }

    // ---- B1: codebox full fields ----------------------------------------

    #[test]
    fn ctb_write_codebox_full_fields() {
        let mut doc = Document::new();
        let codebox = AnchoredObject::CodeBox(CodeBox {
            char_offset: 0,
            justification: Justification::Center,
            text: "line1\nline2 йцукенгшщз".to_owned(),
            syntax: "python".to_owned(),
            width: 297,
            height: 50,
            width_in_pixels: true,
            highlight_brackets: true,
            show_line_numbers: false,
        });
        let mut content = NodeContent::from_plain_text("body");
        content.anchors = vec![codebox];
        doc.create_node(NodeId::ROOT, NodeData::new("codebox node"), content)
            .expect("create node");

        let tmp = save_temp(&doc);
        let conn = open_conn(&tmp.path);
        let row: (i64, String, String, String, i64, i64, i64, i64, i64) = conn
            .query_row(
                "SELECT offset, justification, txt, syntax, width, height, is_width_pix, do_highl_bra, do_show_linenum FROM codebox",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?, row.get(5)?, row.get(6)?, row.get(7)?, row.get(8)?)),
            )
            .expect("codebox row");
        assert_eq!(row.0, 0);
        assert_eq!(row.1, "center");
        assert_eq!(row.2, "line1\nline2 йцукенгшщз");
        assert_eq!(row.3, "python");
        assert_eq!(row.4, 297);
        assert_eq!(row.5, 50);
        assert_eq!(row.6, 1);
        assert_eq!(row.7, 1);
        assert_eq!(row.8, 0);

        let back = load_ctb(&tmp.path).expect("reload");
        let AnchoredObject::CodeBox(back_box) = &back
            .document
            .tree
            .preorder()
            .into_iter()
            .next()
            .map(|id| back.document.node(id).unwrap())
            .unwrap()
            .content
            .anchors[0]
        else {
            panic!("expected codebox");
        };
        assert_eq!(back_box.text, "line1\nline2 йцукенгшщз");
        assert_eq!(back_box.syntax, "python");
        assert_eq!(back_box.width, 297);
        assert_eq!(back_box.height, 50);
        assert!(back_box.width_in_pixels);
        assert!(back_box.highlight_brackets);
        assert!(!back_box.show_line_numbers);
    }

    // ---- B2: heavy and light grid ----------------------------------------

    #[test]
    fn ctb_write_grid_heavy_light() {
        let heavy_xml = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<table col_widths=\"105,75\"><row><cell>a</cell><cell>b</cell></row></table>\n";
        let light_xml = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<table col_widths=\"105,75\" is_light=\"1\"><row><cell>c</cell><cell>d</cell></row></table>\n";
        let heavy = AnchoredObject::TableHeavy(Table {
            char_offset: 0,
            justification: Justification::Left,
            text: heavy_xml.to_owned(),
            col_min: 60,
            col_max: 60,
        });
        let light = AnchoredObject::TableLight(Table {
            char_offset: 1,
            justification: Justification::Right,
            text: light_xml.to_owned(),
            col_min: 75,
            col_max: 90,
        });

        let mut doc = Document::new();
        let mut content = NodeContent::from_plain_text("body");
        content.anchors = vec![heavy, light];
        doc.create_node(NodeId::ROOT, NodeData::new("grid node"), content)
            .expect("create node");

        let tmp = save_temp(&doc);
        let conn = open_conn(&tmp.path);
        let grids: Vec<(i64, String, String, i64, i64)> = conn
            .prepare(
                "SELECT offset, justification, txt, col_min, col_max FROM grid ORDER BY offset",
            )
            .expect("prepare grid")
            .query_map([], |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                ))
            })
            .expect("map")
            .collect::<Result<Vec<_>, _>>()
            .expect("collect");
        // Inverse transform: heavy k0 R=0; light k1 O=1 + 1 = 2.
        assert_eq!(grids[0].0, 0);
        assert_eq!(grids[0].2, heavy_xml);
        assert_eq!(grids[0].3, 60);
        assert_eq!(grids[0].4, 60);
        assert_eq!(grids[1].0, 2);
        assert_eq!(grids[1].1, "right");
        assert_eq!(grids[1].2, light_xml);
        assert_eq!(grids[1].3, 75);
        assert_eq!(grids[1].4, 90);
    }

    // ---- B3: four image variants -----------------------------------------

    #[test]
    fn ctb_write_image_four_variants() {
        let png_bytes = vec![137u8, 80, 78, 71, 13, 10, 26, 10];
        let png = AnchoredObject::ImagePng(ImagePng {
            char_offset: 0,
            justification: Justification::Left,
            png: png_bytes.clone(),
            link: "webs http://example.com".to_owned(),
        });
        let anchor_collapsed = AnchoredObject::ImageAnchor(ImageAnchor {
            char_offset: 1,
            justification: Justification::Left,
            anchor_name: "h1-1".to_owned(),
            state: AnchorExpandedState::Collapsed,
        });
        let anchor_expanded = AnchoredObject::ImageAnchor(ImageAnchor {
            char_offset: 2,
            justification: Justification::Center,
            anchor_name: "h2-2".to_owned(),
            state: AnchorExpandedState::Expanded,
        });
        let anchor_none = AnchoredObject::ImageAnchor(ImageAnchor {
            char_offset: 3,
            justification: Justification::Left,
            anchor_name: "plain-name".to_owned(),
            state: AnchorExpandedState::None,
        });
        let latex = AnchoredObject::ImageLatex(ImageLatex {
            char_offset: 4,
            justification: Justification::Left,
            latex: "a^2+b^2=c^2".to_owned(),
        });
        let embfile = AnchoredObject::ImageEmbFile(EmbeddedFile {
            char_offset: 5,
            justification: Justification::Left,
            file_name: "doc.txt".to_owned(),
            blob: b"embedded bytes".to_vec(),
            time: 1565442560,
        });

        let mut doc = Document::new();
        let mut content = NodeContent::from_plain_text("body!!");
        content.anchors = vec![
            png,
            anchor_collapsed,
            anchor_expanded,
            anchor_none,
            latex,
            embfile,
        ];
        doc.create_node(NodeId::ROOT, NodeData::new("image node"), content)
            .expect("create node");

        let tmp = save_temp(&doc);
        let conn = open_conn(&tmp.path);
        let images: Vec<(String, String, Vec<u8>, String, i64)> = conn
            .prepare("SELECT anchor, filename, png, link, time FROM image ORDER BY offset")
            .expect("prepare image")
            .query_map([], |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                ))
            })
            .expect("map")
            .collect::<Result<Vec<_>, _>>()
            .expect("collect");

        assert_eq!(images.len(), 6);
        // PNG: anchor "", filename "", blob bytes, link preserved.
        assert_eq!(images[0].0, "");
        assert_eq!(images[0].1, "");
        assert_eq!(images[0].2, png_bytes);
        assert_eq!(images[0].3, "webs http://example.com");
        assert_eq!(images[0].4, 0);
        // Collapsed anchor: link carries state:coll.
        assert_eq!(images[1].0, "h1-1");
        assert_eq!(images[1].3, "state:coll");
        // Expanded / None anchors: empty link.
        assert_eq!(images[2].0, "h2-2");
        assert_eq!(images[2].3, "");
        assert_eq!(images[3].0, "plain-name");
        assert_eq!(images[3].3, "");
        // LaTeX: special filename, UTF-8 source blob, empty link, time 0.
        assert_eq!(images[4].1, "__ct_special.tex");
        assert_eq!(images[4].2, b"a^2+b^2=c^2".to_vec());
        assert_eq!(images[4].3, "");
        assert_eq!(images[4].4, 0);
        // Embedded file: original filename, raw blob, time.
        assert_eq!(images[5].1, "doc.txt");
        assert_eq!(images[5].2, b"embedded bytes".to_vec());
        assert_eq!(images[5].4, 1565442560);
    }

    // ---- B4: same-offset tie-break and inverse transform -----------------

    #[test]
    fn ctb_write_same_offset_tiebreak_inverse() {
        let codebox = AnchoredObject::CodeBox(CodeBox {
            char_offset: 0,
            justification: Justification::Left,
            text: "cb".to_owned(),
            syntax: "python".to_owned(),
            width: 100,
            height: 40,
            width_in_pixels: false,
            highlight_brackets: false,
            show_line_numbers: false,
        });
        let grid = AnchoredObject::TableHeavy(Table {
            char_offset: 0,
            justification: Justification::Left,
            text: "<table/>".to_owned(),
            col_min: 60,
            col_max: 60,
        });
        let image = AnchoredObject::ImagePng(ImagePng {
            char_offset: 0,
            justification: Justification::Left,
            png: vec![1, 2, 3],
            link: String::new(),
        });

        // Pure inverse-vector: codebox=0, grid=1, image=2 at shared offset 0.
        let raw = inverse_anchor_offsets(&[codebox.clone(), grid.clone(), image.clone()]);
        assert_eq!(raw, vec![0, 1, 2]);

        let mut doc = Document::new();
        let mut content = NodeContent::from_plain_text("body");
        content.anchors = vec![codebox, grid, image];
        doc.create_node(NodeId::ROOT, NodeData::new("tiebreak node"), content)
            .expect("create node");

        let tmp = save_temp(&doc);
        let conn = open_conn(&tmp.path);
        let codebox_offset: i64 = conn
            .query_row("SELECT offset FROM codebox", [], |row| row.get(0))
            .unwrap();
        let grid_offset: i64 = conn
            .query_row("SELECT offset FROM grid", [], |row| row.get(0))
            .unwrap();
        let image_offset: i64 = conn
            .query_row("SELECT offset FROM image", [], |row| row.get(0))
            .unwrap();
        assert_eq!(codebox_offset, 0);
        assert_eq!(grid_offset, 1);
        assert_eq!(image_offset, 2);
    }

    // ---- B5: shared node rows -------------------------------------------

    #[test]
    fn ctb_write_shared_node_no_node_or_anchor_rows() {
        let mut doc = Document::new();
        let mut master_content = NodeContent::from_plain_text("master body");
        master_content.anchors = vec![AnchoredObject::CodeBox(CodeBox {
            char_offset: 0,
            justification: Justification::Left,
            text: "cb".to_owned(),
            syntax: "python".to_owned(),
            width: 100,
            height: 40,
            width_in_pixels: false,
            highlight_brackets: false,
            show_line_numbers: false,
        })];
        let master = doc
            .create_node(NodeId::ROOT, NodeData::new("master"), master_content)
            .expect("master node");

        let shared1 = doc
            .create_node(NodeId::ROOT, NodeData::new("shared 1"), NodeContent::new())
            .expect("shared 1");
        doc.tree
            .get_mut(shared1)
            .expect("shared1 entry")
            .shared_master_id = Some(master);
        let shared2 = doc
            .create_node(NodeId::ROOT, NodeData::new("shared 2"), NodeContent::new())
            .expect("shared 2");
        doc.tree
            .get_mut(shared2)
            .expect("shared2 entry")
            .shared_master_id = Some(master);

        let tmp = save_temp(&doc);
        let conn = open_conn(&tmp.path);
        assert_eq!(row_count(&conn, "node"), 1);
        assert_eq!(row_count(&conn, "codebox"), 1);

        for shared in [shared1, shared2] {
            let node_rows: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM node WHERE node_id = ?",
                    [shared.raw()],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(node_rows, 0, "shared node must not have a node row");
            let master_id: i64 = conn
                .query_row(
                    "SELECT master_id FROM children WHERE node_id = ?",
                    [shared.raw()],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(master_id, master.raw());
            for table in ["codebox", "grid", "image"] {
                let rows: i64 = conn
                    .query_row(
                        &format!("SELECT COUNT(*) FROM {table} WHERE node_id = ?"),
                        [shared.raw()],
                        |row| row.get(0),
                    )
                    .unwrap();
                assert_eq!(rows, 0);
            }
        }
    }

    // ---- B6: bookmarks with dangling id ----------------------------------

    #[test]
    fn ctb_write_bookmarks_sequence_and_dangling() {
        let mut doc = new_plain_doc("bookmark node", "body");
        let first = doc.tree.preorder()[0];
        doc.bookmarks = vec![Bookmark::new(first, 1), Bookmark::new(NodeId::new(99), 2)];

        let tmp = save_temp(&doc);
        let conn = open_conn(&tmp.path);
        let rows: Vec<(i64, i64)> = conn
            .prepare("SELECT node_id, sequence FROM bookmark ORDER BY sequence")
            .expect("prepare bookmark")
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
            .expect("map")
            .collect::<Result<Vec<_>, _>>()
            .expect("collect");
        assert_eq!(rows, vec![(first.raw(), 1), (99, 2)]);
    }

    // ---- B7: rich text render round-trip ---------------------------------

    #[test]
    fn ctb_write_rich_text_roundtrip() {
        let mut doc = Document::new();
        let style = SpanStyle {
            weight: Some(Weight::Heavy),
            italic: true,
            ..SpanStyle::default()
        };
        let blocks = vec![Block::new(
            Some(Justification::Center),
            vec![TextSpan::new("Привет ", style), TextSpan::plain("мир 🎉")],
        )];
        let mut data = NodeData::new("rich node");
        data.syntax = RICH_TEXT_SYNTAX.to_owned();
        doc.create_node(
            NodeId::ROOT,
            data,
            NodeContent::from_parts(blocks.clone(), vec![]),
        )
        .expect("create rich node");

        let tmp = save_temp(&doc);
        let back = load_ctb(&tmp.path).expect("reload");
        let id = back.document.tree.preorder()[0];
        let entry = back.document.node(id).unwrap();
        assert_eq!(
            entry.content.blocks, blocks,
            "loaded blocks match source IR"
        );
        let spans = &entry.content.blocks[0].spans;
        assert_eq!(spans[0].text, "Привет ");
        assert_eq!(spans[0].style.weight, Some(Weight::Heavy));
        assert!(spans[0].style.italic);
        assert_eq!(spans[1].text, "мир 🎉");
        assert!(spans[1].style.is_plain());

        // The persisted node.txt carries the canonical markup, not plain text.
        let conn = open_conn(&tmp.path);
        let txt: String = conn
            .query_row("SELECT txt FROM node", [], |row| row.get(0))
            .unwrap();
        assert!(txt.contains("<rich_text"));
        assert!(txt.contains("Привет "));
    }

    // ---- B7b: F-01 regression: single-span rich text with XML entities ----

    #[test]
    fn ctb_write_rich_text_entities_roundtrip_semantic_equal() {
        let mut doc = Document::new();
        let blocks = vec![Block::new(
            None,
            vec![TextSpan::plain("a < b & \"c\" dsecond")],
        )];
        let mut data = NodeData::new("rich entities");
        data.syntax = RICH_TEXT_SYNTAX.to_owned();
        doc.create_node(
            NodeId::ROOT,
            data,
            NodeContent::from_parts(blocks.clone(), vec![]),
        )
        .expect("create rich node");

        let tmp = save_temp(&doc);
        let back = load_ctb(&tmp.path).expect("reload");
        let id = back.document.tree.preorder()[0];
        let entry = back.document.node(id).unwrap();
        assert_eq!(
            entry.content.blocks, blocks,
            "entities survive the round-trip"
        );
        assert_eq!(entry.content.plain_text(), "a < b & \"c\" dsecond");
    }

    // ---- B7c: F-02 regression: non-Ctb provenance offsets are not doubled ----

    #[test]
    fn ctb_write_non_ctb_provenance_offsets_not_double_added() {
        // A document loaded from a `.ctx` carries normalized offsets but is
        // tagged `Ctx`; the writer applies the `R_k = O_k + k` inverse transform
        // exactly once, regardless of storage provenance.
        let mut doc = Document::with_storage_kind(StorageKind::Ctx);
        let codebox = AnchoredObject::CodeBox(CodeBox {
            char_offset: 2,
            justification: Justification::Left,
            text: "cb".to_owned(),
            syntax: "python".to_owned(),
            width: 100,
            height: 40,
            width_in_pixels: false,
            highlight_brackets: false,
            show_line_numbers: false,
        });
        let png = AnchoredObject::ImagePng(ImagePng {
            char_offset: 3,
            justification: Justification::Left,
            png: vec![1, 2, 3],
            link: String::new(),
        });
        let mut content = NodeContent::from_plain_text("body text");
        content.anchors = vec![codebox, png];
        doc.create_node(NodeId::ROOT, NodeData::new("ctx provenance"), content)
            .expect("create node");

        let tmp = save_temp(&doc);
        let conn = open_conn(&tmp.path);
        let codebox_offset: i64 = conn
            .query_row("SELECT offset FROM codebox", [], |row| row.get(0))
            .unwrap();
        let image_offset: i64 = conn
            .query_row("SELECT offset FROM image", [], |row| row.get(0))
            .unwrap();
        // k0: R = 2; k1: R = 3 + 1 = 4.
        assert_eq!(codebox_offset, 2);
        assert_eq!(image_offset, 4);

        let back = load_ctb(&tmp.path).expect("reload");
        let id = back.document.tree.preorder()[0];
        let entry = back.document.node(id).unwrap();
        let offsets: Vec<usize> = entry
            .content
            .anchors
            .iter()
            .map(AnchoredObject::char_offset)
            .collect();
        assert_eq!(offsets, vec![2, 3]);
    }

    // ---- B8: empty document and plain unicode ----------------------------

    #[test]
    fn ctb_write_empty_document_plain_unicode() {
        let empty = Document::new();
        let tmp = save_temp(&empty);
        let conn = open_conn(&tmp.path);
        for table in ["node", "codebox", "grid", "image", "children", "bookmark"] {
            assert_eq!(row_count(&conn, table), 0, "{table} must be empty");
        }

        let unicode = new_plain_doc("unicode", "中文 йцукенгшщз 🎉 emoji");
        let tmp2 = save_temp(&unicode);
        let back = load_ctb(&tmp2.path).expect("reload");
        let id = back.document.tree.preorder()[0];
        assert_eq!(
            back.document.node(id).unwrap().content.plain_text(),
            "中文 йцукенгшщз 🎉 emoji"
        );
    }

    // ---- B9: bitfield vectors from fixture -------------------------------

    #[test]
    fn ctb_write_bitfield_vectors_roundtrip() {
        let loaded = load_ctb(&fixture("test_документ.ctb")).expect("fixture loads");
        let tmp = save_temp(&loaded.document);
        let conn = open_conn(&tmp.path);
        let node4: (i64, i64, i64) = conn
            .query_row(
                "SELECT is_ro, is_richtxt, level FROM node WHERE node_id = 4",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .expect("node4 row");
        assert_eq!(node4.0, 91);
        assert_eq!(node4.1, 133693447);
        assert_eq!(node4.2, 0);

        // level bitfield: node 6 = 3, node 8 = 1, node 9 = 2.
        let level_of = |id: i64| -> i64 {
            conn.query_row("SELECT level FROM node WHERE node_id = ?", [id], |row| {
                row.get(0)
            })
            .expect("level row")
        };
        assert_eq!(level_of(6), 3);
        assert_eq!(level_of(8), 1);
        assert_eq!(level_of(9), 2);

        let back = load_ctb(&tmp.path).expect("reload");
        let entry = back.document.node(NodeId::new(4)).unwrap();
        assert!(entry.data.is_readonly);
        assert_eq!(entry.data.custom_icon_id, 45);
        assert!(
            back.document
                .node(NodeId::new(8))
                .unwrap()
                .data
                .exclude_me_from_search
        );
        assert!(
            back.document
                .node(NodeId::new(9))
                .unwrap()
                .data
                .exclude_children_from_search
        );
    }

    // ---- B10: invalid document rejection --------------------------------

    #[test]
    fn ctb_write_rejects_invalid_document() {
        // Dangling shared master.
        let mut dangling = Document::new();
        let node = dangling
            .create_node(NodeId::ROOT, NodeData::new("orphan"), NodeContent::new())
            .expect("node");
        dangling.tree.get_mut(node).unwrap().shared_master_id = Some(NodeId::new(999));
        let result = save_ctb(
            std::env::temp_dir().join("ct-storage-t21-dangling.ctb"),
            &dangling,
        );
        assert!(matches!(result, Err(CtbWriteError::InvalidDocument(_))));
        let _ = std::fs::remove_file(std::env::temp_dir().join("ct-storage-t21-dangling.ctb"));

        // Anchor offset beyond the node text length.
        let mut overflow = Document::new();
        let mut content = NodeContent::from_plain_text("abc");
        content.anchors = vec![AnchoredObject::CodeBox(CodeBox {
            char_offset: 5,
            justification: Justification::Left,
            text: "cb".to_owned(),
            syntax: "python".to_owned(),
            width: 100,
            height: 40,
            width_in_pixels: false,
            highlight_brackets: false,
            show_line_numbers: false,
        })];
        overflow
            .create_node(NodeId::ROOT, NodeData::new("overflow"), content)
            .expect("node");
        let result = save_ctb(
            std::env::temp_dir().join("ct-storage-t21-overflow.ctb"),
            &overflow,
        );
        assert!(matches!(result, Err(CtbWriteError::InvalidDocument(_))));
        let _ = std::fs::remove_file(std::env::temp_dir().join("ct-storage-t21-overflow.ctb"));
    }

    // ---- C1: missing parent directory ------------------------------------

    #[test]
    fn ctb_write_missing_parent_is_io() {
        let doc = new_plain_doc("x", "y");
        let result = save_ctb(
            std::env::temp_dir()
                .join("ct-storage-no-such-dir-xyz")
                .join("x.ctb"),
            &doc,
        );
        assert!(matches!(result, Err(CtbWriteError::Io(_))));
    }

    // ---- C2: failed write leaves target byte-identical -------------------

    #[test]
    fn ctb_write_failure_keeps_target() {
        let target = std::env::temp_dir().join("ct-storage-t21-target.ctb");
        std::fs::write(&target, b"original target bytes").expect("seed target");

        let mut dangling = Document::new();
        let node = dangling
            .create_node(NodeId::ROOT, NodeData::new("orphan"), NodeContent::new())
            .expect("node");
        dangling.tree.get_mut(node).unwrap().shared_master_id = Some(NodeId::new(999));

        let result = save_ctb(&target, &dangling);
        assert!(result.is_err());
        let kept = std::fs::read(&target).expect("target still readable");
        assert_eq!(kept, b"original target bytes");

        // No temporary database or journal/WAL/SHM sidecar left behind.
        for entry in std::fs::read_dir(std::env::temp_dir()).expect("read temp dir") {
            let name = entry.expect("entry").file_name();
            let name = name.to_string_lossy();
            if name.starts_with("ct-storage-t21-target") {
                assert!(!name.ends_with("-journal"));
                assert!(!name.ends_with("-wal"));
                assert!(!name.ends_with("-shm"));
            }
        }
        let _ = std::fs::remove_file(&target);
    }

    // ---- C4: overwrite existing target -----------------------------------

    #[test]
    fn ctb_write_overwrites_existing_target() {
        let first = new_plain_doc("first", "first body");
        let tmp = save_temp(&first);
        let second = new_plain_doc("second", "second body");
        save_ctb(&tmp.path, &second).expect("overwrite target");
        let back = load_ctb(&tmp.path).expect("reload after overwrite");
        let id = back.document.tree.preorder()[0];
        assert_eq!(back.document.node(id).unwrap().data.name, "second");
        assert_eq!(
            back.document.node(id).unwrap().content.plain_text(),
            "second body"
        );
    }

    // ---- Raw schema: columns and derived flags --------------------------

    #[test]
    fn ctb_write_raw_schema_columns_and_flags() {
        let doc = new_plain_doc("schema", "body");
        let tmp = save_temp(&doc);
        let conn = open_conn(&tmp.path);

        assert_eq!(
            columns(&conn, "node"),
            vec![
                "node_id",
                "name",
                "txt",
                "syntax",
                "tags",
                "is_ro",
                "is_richtxt",
                "has_codebox",
                "has_table",
                "has_image",
                "level",
                "ts_creation",
                "ts_lastsave"
            ]
        );
        assert_eq!(
            columns(&conn, "codebox"),
            vec![
                "node_id",
                "offset",
                "justification",
                "txt",
                "syntax",
                "width",
                "height",
                "is_width_pix",
                "do_highl_bra",
                "do_show_linenum"
            ]
        );
        assert_eq!(
            columns(&conn, "grid"),
            vec![
                "node_id",
                "offset",
                "justification",
                "txt",
                "col_min",
                "col_max"
            ]
        );
        assert_eq!(
            columns(&conn, "image"),
            vec![
                "node_id",
                "offset",
                "justification",
                "anchor",
                "png",
                "filename",
                "link",
                "time"
            ]
        );
        assert_eq!(
            columns(&conn, "children"),
            vec!["node_id", "father_id", "sequence", "master_id"]
        );
        assert_eq!(columns(&conn, "bookmark"), vec!["node_id", "sequence"]);

        // A plain node without anchors: has_* flags all zero; master_id 0.
        let flags: (i64, i64, i64, i64) = conn
            .query_row(
                "SELECT has_codebox, has_table, has_image, master_id FROM node, children",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .expect("flags row");
        assert_eq!(flags, (0, 0, 0, 0));
    }
}

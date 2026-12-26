//! Read-only loader for CherryTree `.ctb` SQLite documents.
//!
//! The loader never writes to the database: it opens the file with
//! `SQLITE_OPEN_READ_ONLY`, runs `PRAGMA quick_check`, inspects the actual
//! table columns via `PRAGMA table_info`, snapshots every row losslessly, and
//! projects the rows into the frozen `ct-core` document model.
//!
//! Schema history and compatibility rules are documented in
//! `docs/rust/spec/ctb-schema.md`.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

use ct_core::{
    AnchorExpandedState, AnchoredObject, Bookmark, CodeBox, Document, EmbeddedFile, ImageAnchor,
    ImageLatex, ImagePng, IsRichtxtBits, IsRoBits, Justification, LevelBits, NodeContent, NodeData,
    NodeEntry, NodeId, RICH_TEXT_SYNTAX, StorageKind, Table,
};
use ct_format::FormatError;
use rusqlite::{Connection, OpenFlags, types::ValueRef};
use thiserror::Error;

/// The six tables created by upstream `CtStorageSqlite::_create_all_tables_in_db`.
pub const TABLE_NAMES: [&str; 6] = ["node", "codebox", "grid", "image", "children", "bookmark"];

/// Required columns in the `node` table; `ts_creation`/`ts_lastsave` are legacy-optional.
pub const NODE_REQUIRED_COLUMNS: &[&str] = &[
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
];

/// Required columns in the `codebox` table.
pub const CODEBOX_REQUIRED_COLUMNS: &[&str] = &[
    "node_id",
    "offset",
    "justification",
    "txt",
    "syntax",
    "width",
    "height",
    "is_width_pix",
    "do_highl_bra",
    "do_show_linenum",
];

/// Required columns in the `grid` table.
pub const GRID_REQUIRED_COLUMNS: &[&str] = &[
    "node_id",
    "offset",
    "justification",
    "txt",
    "col_min",
    "col_max",
];

/// Required columns in the `image` table; `filename`/`link`/`time` are legacy-optional.
pub const IMAGE_REQUIRED_COLUMNS: &[&str] =
    &["node_id", "offset", "justification", "anchor", "png"];

/// Required columns in the `children` table; `master_id` is legacy-optional.
pub const CHILDREN_REQUIRED_COLUMNS: &[&str] = &["node_id", "father_id", "sequence"];

/// Required columns in the `bookmark` table.
pub const BOOKMARK_REQUIRED_COLUMNS: &[&str] = &["node_id", "sequence"];

/// Errors raised while loading a `.ctb` document.
#[derive(Debug, Error)]
pub enum StorageError {
    /// SQLite open/query failure.
    #[error("sqlite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    /// `PRAGMA quick_check` reported corruption.
    #[error("sqlite integrity check failed: {0}")]
    CorruptDatabase(String),
    /// One of the six expected tables is absent.
    #[error("missing required table '{0}'")]
    MissingTable(&'static str),
    /// A required column is absent.
    #[error("missing required column {table}.{column}")]
    MissingColumn {
        /// SQLite table name.
        table: &'static str,
        /// Missing column name.
        column: &'static str,
    },
    /// A tree node or shared-master node has no properties row.
    #[error("node properties missing for node {0}")]
    MissingNode(i64),
    /// The `children` table cannot form a valid tree.
    #[error("invalid node tree: {0}")]
    InvalidTree(String),
    /// A persisted anchor offset is negative or, after the §5 placeholder
    /// subtraction, beyond the node text length.
    #[error("invalid anchor offset {offset} for node {node_id} (text length {text_len} scalars)")]
    InvalidAnchorOffset {
        /// Node owning the anchored object.
        node_id: i64,
        /// Raw offset value from storage (negative case), or the normalized
        /// offset after subtracting the prior anchor placeholders.
        offset: i64,
        /// Unicode scalar length of the parsed node text.
        text_len: usize,
    },
    /// The rich-text markup in a `node.txt` slot is malformed XML.
    #[error("ctb markup error: {0}")]
    Markup(#[from] FormatError),
    /// Error propagated from `ct-core` tree insertion.
    #[error("core model error: {0}")]
    Core(#[from] ct_core::CoreError),
}

/// Lossless SQLite cell snapshot used for exact table comparison.
#[derive(Debug, Clone, PartialEq)]
pub enum RawCell {
    /// SQL NULL.
    Null,
    /// SQL INTEGER.
    Integer(i64),
    /// SQL REAL.
    Real(f64),
    /// SQL TEXT with valid UTF-8.
    Text(String),
    /// SQL TEXT with non-UTF-8 bytes (kept losslessly).
    InvalidText(Vec<u8>),
    /// SQL BLOB.
    Blob(Vec<u8>),
}

impl RawCell {
    fn from_value_ref(value: ValueRef<'_>) -> Self {
        match value {
            ValueRef::Null => Self::Null,
            ValueRef::Integer(v) => Self::Integer(v),
            ValueRef::Real(v) => Self::Real(v),
            ValueRef::Text(bytes) => match std::str::from_utf8(bytes) {
                Ok(text) => Self::Text(text.to_owned()),
                Err(_) => Self::InvalidText(bytes.to_owned()),
            },
            ValueRef::Blob(bytes) => Self::Blob(bytes.to_owned()),
        }
    }
}

/// A raw table snapshot: actual column names in `PRAGMA table_info` order and
/// every row in canonical key order.
#[derive(Debug, Clone, PartialEq)]
pub struct RawTable {
    /// SQLite table name.
    pub name: &'static str,
    /// Column names in `PRAGMA table_info` order.
    pub columns: Vec<String>,
    /// Rows in canonical order; each row has one cell per column.
    pub rows: Vec<Vec<RawCell>>,
}

impl RawTable {
    /// Position of `column` in [`Self::columns`].
    #[must_use]
    pub fn column_index(&self, column: &str) -> Option<usize> {
        self.columns.iter().position(|name| name == column)
    }

    /// Cell at `column` in `row`, or `None` when the column is absent.
    #[must_use]
    pub fn cell<'a>(&self, row: &'a [RawCell], column: &str) -> Option<&'a RawCell> {
        self.column_index(column).and_then(|index| row.get(index))
    }
}

/// Lossless snapshot of all six upstream `.ctb` tables.
#[derive(Debug, Clone, PartialEq)]
pub struct RawTables {
    /// `node` table rows, ordered by `node_id`.
    pub node: RawTable,
    /// `codebox` table rows, ordered by `node_id, offset`.
    pub codebox: RawTable,
    /// `grid` table rows, ordered by `node_id, offset`.
    pub grid: RawTable,
    /// `image` table rows, ordered by `node_id, offset`.
    pub image: RawTable,
    /// `children` table rows, ordered by `father_id, sequence, node_id`.
    pub children: RawTable,
    /// `bookmark` table rows, ordered by `node_id, sequence`.
    pub bookmark: RawTable,
}

impl RawTables {
    /// Look up a snapshot by its SQLite table name.
    #[must_use]
    pub fn table(&self, name: &str) -> Option<&RawTable> {
        match name {
            "node" => Some(&self.node),
            "codebox" => Some(&self.codebox),
            "grid" => Some(&self.grid),
            "image" => Some(&self.image),
            "children" => Some(&self.children),
            "bookmark" => Some(&self.bookmark),
            _ => None,
        }
    }
}

/// Actual columns discovered in a `.ctb` database.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CtbSchema {
    /// `node` columns.
    pub node_columns: Vec<String>,
    /// `codebox` columns.
    pub codebox_columns: Vec<String>,
    /// `grid` columns.
    pub grid_columns: Vec<String>,
    /// `image` columns.
    pub image_columns: Vec<String>,
    /// `children` columns.
    pub children_columns: Vec<String>,
    /// `bookmark` columns.
    pub bookmark_columns: Vec<String>,
}

impl CtbSchema {
    /// Whether `table` has `column`.
    #[must_use]
    pub fn has_column(&self, table: &str, column: &str) -> bool {
        self.columns(table)
            .is_some_and(|columns| columns.iter().any(|name| name == column))
    }

    /// Columns of a known table.
    #[must_use]
    pub fn columns(&self, table: &str) -> Option<&[String]> {
        match table {
            "node" => Some(&self.node_columns),
            "codebox" => Some(&self.codebox_columns),
            "grid" => Some(&self.grid_columns),
            "image" => Some(&self.image_columns),
            "children" => Some(&self.children_columns),
            "bookmark" => Some(&self.bookmark_columns),
            _ => None,
        }
    }

    /// Whether `node.ts_creation` and `node.ts_lastsave` are both present.
    #[must_use]
    pub fn has_node_timestamps(&self) -> bool {
        self.has_column("node", "ts_creation") && self.has_column("node", "ts_lastsave")
    }

    /// Whether all legacy `image.filename/link/time` columns are present.
    #[must_use]
    pub fn has_image_metadata(&self) -> bool {
        self.has_column("image", "filename")
            && self.has_column("image", "link")
            && self.has_column("image", "time")
    }

    /// Whether `children.master_id` is present.
    #[must_use]
    pub fn has_children_master_id(&self) -> bool {
        self.has_column("children", "master_id")
    }
}

/// Result of loading a `.ctb` document.
#[derive(Debug, Clone, PartialEq)]
pub struct CtbLoadResult {
    /// Projected core document model.
    pub document: Document,
    /// Actual legacy/current column presence.
    pub schema: CtbSchema,
    /// Lossless snapshot of all six tables.
    pub raw: RawTables,
}

/// Load a `.ctb` document read-only and project it into `ct-core` types.
///
/// The database is opened with `SQLITE_OPEN_READ_ONLY`; obsolete columns are
/// defaulted in memory and are never altered on disk (upstream `_fix_db_tables`
/// is a write-path operation).
pub fn load_ctb(path: &Path) -> Result<CtbLoadResult, StorageError> {
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    check_integrity(&conn)?;
    let schema = detect_schema(&conn)?;
    let raw = RawTables {
        node: read_raw_table(&conn, "node", "node_id ASC")?,
        codebox: read_raw_table(&conn, "codebox", "node_id ASC, offset ASC")?,
        grid: read_raw_table(&conn, "grid", "node_id ASC, offset ASC")?,
        image: read_raw_table(&conn, "image", "node_id ASC, offset ASC")?,
        children: read_raw_table(
            &conn,
            "children",
            "father_id ASC, sequence ASC, node_id ASC",
        )?,
        bookmark: read_raw_table(&conn, "bookmark", "node_id ASC, sequence ASC")?,
    };
    let document = build_document(&raw, &schema)?;
    Ok(CtbLoadResult {
        document,
        schema,
        raw,
    })
}

fn check_integrity(conn: &Connection) -> Result<(), StorageError> {
    let mut stmt = conn.prepare("PRAGMA quick_check")?;
    let rows = stmt
        .query_map([], |row| row.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    if rows.len() == 1 && rows[0].eq_ignore_ascii_case("ok") {
        Ok(())
    } else {
        Err(StorageError::CorruptDatabase(rows.join("; ")))
    }
}

fn table_columns(conn: &Connection, table: &'static str) -> Result<Vec<String>, StorageError> {
    let exists: i64 = conn.query_row(
        "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
        [table],
        |row| row.get(0),
    )?;
    if exists == 0 {
        return Err(StorageError::MissingTable(table));
    }
    let mut stmt = conn.prepare(&format!("PRAGMA table_info({table})"))?;
    let columns = stmt
        .query_map([], |row| row.get::<_, String>(1))?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(columns)
}

fn require_columns(
    table: &'static str,
    actual: &[String],
    required: &[&'static str],
) -> Result<(), StorageError> {
    for column in required {
        if !actual.iter().any(|name| name == column) {
            return Err(StorageError::MissingColumn { table, column });
        }
    }
    Ok(())
}

fn detect_schema(conn: &Connection) -> Result<CtbSchema, StorageError> {
    let node_columns = table_columns(conn, "node")?;
    require_columns("node", &node_columns, NODE_REQUIRED_COLUMNS)?;
    let codebox_columns = table_columns(conn, "codebox")?;
    require_columns("codebox", &codebox_columns, CODEBOX_REQUIRED_COLUMNS)?;
    let grid_columns = table_columns(conn, "grid")?;
    require_columns("grid", &grid_columns, GRID_REQUIRED_COLUMNS)?;
    let image_columns = table_columns(conn, "image")?;
    require_columns("image", &image_columns, IMAGE_REQUIRED_COLUMNS)?;
    let children_columns = table_columns(conn, "children")?;
    require_columns("children", &children_columns, CHILDREN_REQUIRED_COLUMNS)?;
    let bookmark_columns = table_columns(conn, "bookmark")?;
    require_columns("bookmark", &bookmark_columns, BOOKMARK_REQUIRED_COLUMNS)?;
    Ok(CtbSchema {
        node_columns,
        codebox_columns,
        grid_columns,
        image_columns,
        children_columns,
        bookmark_columns,
    })
}

fn read_raw_table(
    conn: &Connection,
    table: &'static str,
    order_by: &str,
) -> Result<RawTable, StorageError> {
    let columns = table_columns(conn, table)?;
    let sql = format!("SELECT * FROM {table} ORDER BY {order_by}");
    let mut stmt = conn.prepare(&sql)?;
    let column_count = stmt.column_count();
    let rows = stmt
        .query_map([], |row| {
            let mut cells = Vec::with_capacity(column_count);
            for index in 0..column_count {
                cells.push(RawCell::from_value_ref(row.get_ref(index)?));
            }
            Ok(cells)
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(RawTable {
        name: table,
        columns,
        rows,
    })
}

fn cell_text(table: &RawTable, row: &[RawCell], column: &str) -> String {
    match table.cell(row, column) {
        None | Some(RawCell::Null) => String::new(),
        Some(RawCell::Text(text)) => text.clone(),
        Some(RawCell::InvalidText(bytes)) | Some(RawCell::Blob(bytes)) => {
            String::from_utf8_lossy(bytes).into_owned()
        }
        Some(RawCell::Integer(value)) => value.to_string(),
        Some(RawCell::Real(value)) => value.to_string(),
    }
}

fn parse_sqlite_i64(text: &str) -> i64 {
    let trimmed = text.trim_start();
    if let Ok(value) = trimmed.parse::<i64>() {
        return value;
    }
    if let Ok(value) = trimmed.parse::<f64>() {
        return value as i64;
    }
    let mut end = 0;
    let mut seen_dot = false;
    for (index, ch) in trimmed.char_indices() {
        let numeric = ch.is_ascii_digit()
            || (index == 0 && (ch == '+' || ch == '-'))
            || (ch == '.' && !seen_dot);
        if !numeric {
            break;
        }
        if ch == '.' {
            seen_dot = true;
        }
        end = index + ch.len_utf8();
    }
    trimmed[..end]
        .parse::<f64>()
        .map_or(0, |value| value as i64)
}

fn cell_int(table: &RawTable, row: &[RawCell], column: &str) -> i64 {
    match table.cell(row, column) {
        None | Some(RawCell::Null) => 0,
        Some(RawCell::Integer(value)) => *value,
        Some(RawCell::Real(value)) => *value as i64,
        Some(RawCell::Text(text)) => parse_sqlite_i64(text),
        Some(RawCell::InvalidText(_)) | Some(RawCell::Blob(_)) => 0,
    }
}

fn cell_bytes(table: &RawTable, row: &[RawCell], column: &str) -> Vec<u8> {
    match table.cell(row, column) {
        None | Some(RawCell::Null) => Vec::new(),
        Some(RawCell::Blob(bytes)) | Some(RawCell::InvalidText(bytes)) => bytes.clone(),
        Some(RawCell::Text(text)) => text.as_bytes().to_vec(),
        Some(RawCell::Integer(value)) => value.to_string().into_bytes(),
        Some(RawCell::Real(value)) => value.to_string().into_bytes(),
    }
}

fn decode_justification(raw: &str) -> Justification {
    if raw.is_empty() {
        Justification::Left
    } else {
        Justification::parse(raw).unwrap_or(Justification::Left)
    }
}

fn is_header_anchor_name(name: &str) -> bool {
    let bytes = name.as_bytes();
    if bytes.len() < 4 || bytes[0] != b'h' || !(b'1'..=b'6').contains(&bytes[1]) || bytes[2] != b'-'
    {
        return false;
    }
    bytes[3..].iter().all(u8::is_ascii_digit)
}

/// Whether opening `<table ...>` carries `is_light="1"` (or single quotes).
fn table_is_light(xml: &str) -> bool {
    let bytes = xml.as_bytes();
    let Some(start) = xml.find("<table") else {
        return false;
    };
    let after = start + "<table".len();
    let Some(&next) = bytes.get(after) else {
        return false;
    };
    if !(next.is_ascii_whitespace() || next == b'>' || next == b'/') {
        return false;
    }
    let mut index = after;
    let mut quote = None;
    let end = loop {
        let Some(&byte) = bytes.get(index) else {
            return false;
        };
        if let Some(q) = quote {
            if byte == q {
                quote = None;
            }
        } else if byte == b'"' || byte == b'\'' {
            quote = Some(byte);
        } else if byte == b'>' {
            break index + 1;
        }
        index += 1;
    };
    let tag = &xml[start..end];
    let mut rest = tag;
    while let Some(position) = rest.find("is_light") {
        let before_ok = position == 0
            || rest.as_bytes()[position - 1].is_ascii_whitespace()
            || rest.as_bytes()[position - 1] == b'<';
        let after_name = &rest[position + "is_light".len()..];
        rest = after_name;
        if !before_ok {
            continue;
        }
        let trimmed = after_name.trim_start();
        let Some(value) = trimmed.strip_prefix('=') else {
            continue;
        };
        let value = value.trim_start();
        let parsed = if let Some(rest) = value.strip_prefix('"') {
            rest.split('"').next().unwrap_or("")
        } else if let Some(rest) = value.strip_prefix('\'') {
            rest.split('\'').next().unwrap_or("")
        } else {
            value.split_ascii_whitespace().next().unwrap_or("")
        };
        if parsed == "1" {
            return true;
        }
    }
    false
}

/// Table priority for the §5.2 anchor tie-break: codebox = 0, grid = 1, image = 2.
const PRIORITY_CODEBOX: u8 = 0;
const PRIORITY_GRID: u8 = 1;
const PRIORITY_IMAGE: u8 = 2;

/// One raw anchored row: persisted SQLite offset, table priority and the decoded
/// object with a placeholder offset. Offset normalization happens once, after
/// all three tables for the node are merged (canonical-dump §5.3).
struct RawAnchor {
    raw: i64,
    priority: u8,
    object: AnchoredObject,
}

fn decode_codeboxes(raw: &RawTables, node_id: i64) -> Vec<RawAnchor> {
    let mut out = Vec::new();
    for row in &raw.codebox.rows {
        if cell_int(&raw.codebox, row, "node_id") != node_id {
            continue;
        }
        let raw_offset = cell_int(&raw.codebox, row, "offset");
        let object = AnchoredObject::CodeBox(CodeBox {
            char_offset: 0,
            justification: decode_justification(&cell_text(&raw.codebox, row, "justification")),
            text: cell_text(&raw.codebox, row, "txt"),
            syntax: cell_text(&raw.codebox, row, "syntax"),
            width: cell_int(&raw.codebox, row, "width") as i32,
            height: cell_int(&raw.codebox, row, "height") as i32,
            width_in_pixels: cell_int(&raw.codebox, row, "is_width_pix") != 0,
            highlight_brackets: cell_int(&raw.codebox, row, "do_highl_bra") != 0,
            show_line_numbers: cell_int(&raw.codebox, row, "do_show_linenum") != 0,
        });
        out.push(RawAnchor {
            raw: raw_offset,
            priority: PRIORITY_CODEBOX,
            object,
        });
    }
    out
}

fn decode_grids(raw: &RawTables, node_id: i64) -> Vec<RawAnchor> {
    let mut out = Vec::new();
    for row in &raw.grid.rows {
        if cell_int(&raw.grid, row, "node_id") != node_id {
            continue;
        }
        let raw_offset = cell_int(&raw.grid, row, "offset");
        let text = cell_text(&raw.grid, row, "txt");
        let table = Table {
            char_offset: 0,
            justification: decode_justification(&cell_text(&raw.grid, row, "justification")),
            text: text.clone(),
            col_min: cell_int(&raw.grid, row, "col_min") as i32,
            col_max: cell_int(&raw.grid, row, "col_max") as i32,
        };
        let object = if table_is_light(&text) {
            AnchoredObject::TableLight(table)
        } else {
            AnchoredObject::TableHeavy(table)
        };
        out.push(RawAnchor {
            raw: raw_offset,
            priority: PRIORITY_GRID,
            object,
        });
    }
    out
}

fn decode_images(raw: &RawTables, node_id: i64) -> Vec<RawAnchor> {
    let mut out = Vec::new();
    for row in &raw.image.rows {
        if cell_int(&raw.image, row, "node_id") != node_id {
            continue;
        }
        let raw_offset = cell_int(&raw.image, row, "offset");
        let justification = decode_justification(&cell_text(&raw.image, row, "justification"));
        let anchor = cell_text(&raw.image, row, "anchor");
        let filename = cell_text(&raw.image, row, "filename");
        let link = cell_text(&raw.image, row, "link");
        let png = cell_bytes(&raw.image, row, "png");
        let object = if !anchor.is_empty() {
            let state = if is_header_anchor_name(&anchor) {
                if link.contains("state:coll") {
                    AnchorExpandedState::Collapsed
                } else {
                    AnchorExpandedState::Expanded
                }
            } else {
                AnchorExpandedState::None
            };
            AnchoredObject::ImageAnchor(ImageAnchor {
                char_offset: 0,
                justification,
                anchor_name: anchor,
                state,
            })
        } else if filename == "__ct_special.tex" {
            AnchoredObject::ImageLatex(ImageLatex {
                char_offset: 0,
                justification,
                latex: String::from_utf8_lossy(&png).into_owned(),
            })
        } else if !filename.is_empty() {
            AnchoredObject::ImageEmbFile(EmbeddedFile {
                char_offset: 0,
                justification,
                file_name: filename,
                blob: png,
                time: cell_int(&raw.image, row, "time"),
            })
        } else {
            AnchoredObject::ImagePng(ImagePng {
                char_offset: 0,
                justification,
                png,
                link,
            })
        };
        out.push(RawAnchor {
            raw: raw_offset,
            priority: PRIORITY_IMAGE,
            object,
        });
    }
    out
}

fn build_content(
    raw: &RawTables,
    row: &[RawCell],
    source_id: i64,
) -> Result<NodeContent, StorageError> {
    let txt = cell_text(&raw.node, row, "txt");
    let syntax = cell_text(&raw.node, row, "syntax");
    // §6: rich-text nodes parse the stored markup into normalized blocks/spans;
    // plain-text nodes keep one unstyled span. Parsing errors surface as
    // `StorageError::Markup` (no panic, no swallowed text).
    let mut content = if syntax == RICH_TEXT_SYNTAX {
        ct_format::parse_node_markup(&txt)?
    } else {
        NodeContent::from_plain_text(txt)
    };
    let text_len = content.char_len();

    let mut raw_anchors: Vec<RawAnchor> = Vec::new();
    if cell_int(&raw.node, row, "has_codebox") != 0 {
        raw_anchors.extend(decode_codeboxes(raw, source_id));
    }
    if cell_int(&raw.node, row, "has_table") != 0 {
        raw_anchors.extend(decode_grids(raw, source_id));
    }
    if cell_int(&raw.node, row, "has_image") != 0 {
        raw_anchors.extend(decode_images(raw, source_id));
    }

    // §5.3: a negative raw offset is rejected before normalization; the
    // comparison against `text_len` is performed after the placeholder subtraction.
    for entry in &raw_anchors {
        if entry.raw < 0 {
            return Err(StorageError::InvalidAnchorOffset {
                node_id: source_id,
                offset: entry.raw,
                text_len,
            });
        }
    }
    // §5.2/§5.3: merge the three anchor tables by raw offset ASC; the table
    // priority codebox = 0, grid = 1, image = 2 only breaks same-offset ties.
    // The stable sort keeps same-priority rows in their original table order.
    raw_anchors.sort_by_key(|entry| (entry.raw, entry.priority));

    let mut anchors = Vec::with_capacity(raw_anchors.len());
    for (k, mut entry) in raw_anchors.into_iter().enumerate() {
        let k_i64 = i64::try_from(k).map_err(|_| StorageError::InvalidAnchorOffset {
            node_id: source_id,
            offset: entry.raw,
            text_len,
        })?;
        let normalized = entry.raw.saturating_sub(k_i64);
        let normalized =
            usize::try_from(normalized).map_err(|_| StorageError::InvalidAnchorOffset {
                node_id: source_id,
                offset: entry.raw,
                text_len,
            })?;
        if normalized > text_len {
            return Err(StorageError::InvalidAnchorOffset {
                node_id: source_id,
                offset: i64::try_from(normalized).unwrap_or(i64::MAX),
                text_len,
            });
        }
        entry.object.set_char_offset(normalized);
        anchors.push(entry.object);
    }
    anchors.sort_by_key(AnchoredObject::char_offset);
    content.anchors = anchors;
    Ok(content)
}

fn decode_node_data(raw: &RawTables, row: &[RawCell]) -> NodeData {
    let syntax = cell_text(&raw.node, row, "syntax");
    let mut data = NodeData::new(cell_text(&raw.node, row, "name"));
    data.syntax = syntax;
    data.tags = cell_text(&raw.node, row, "tags");
    data.apply_is_ro_bits(IsRoBits::from_bits_retain(
        cell_int(&raw.node, row, "is_ro") as u64,
    ));
    data.apply_is_richtxt_bits(IsRichtxtBits::from_bits_retain(cell_int(
        &raw.node,
        row,
        "is_richtxt",
    ) as u32));
    data.apply_level_bits(LevelBits::from_bits_retain(
        cell_int(&raw.node, row, "level") as u32,
    ));
    data.ts_creation = cell_int(&raw.node, row, "ts_creation");
    data.ts_last_save = cell_int(&raw.node, row, "ts_lastsave");
    data
}

#[derive(Debug, Clone)]
struct ChildLink {
    node_id: NodeId,
    master_id: Option<NodeId>,
    sequence: i64,
}

fn build_document(raw: &RawTables, schema: &CtbSchema) -> Result<Document, StorageError> {
    let mut node_rows: BTreeMap<i64, usize> = BTreeMap::new();
    for (index, row) in raw.node.rows.iter().enumerate() {
        let node_id = cell_int(&raw.node, row, "node_id");
        if node_rows.insert(node_id, index).is_some() {
            return Err(StorageError::InvalidTree(format!(
                "duplicate node.node_id {node_id}"
            )));
        }
    }

    let mut children_by_father: HashMap<i64, Vec<ChildLink>> = HashMap::new();
    for row in &raw.children.rows {
        let node_id = NodeId::new(cell_int(&raw.children, row, "node_id"));
        let father_id = cell_int(&raw.children, row, "father_id");
        let sequence = cell_int(&raw.children, row, "sequence");
        let master_raw = if schema.has_children_master_id() {
            cell_int(&raw.children, row, "master_id")
        } else {
            0
        };
        let master_id = (master_raw > 0).then(|| NodeId::new(master_raw));
        children_by_father
            .entry(father_id)
            .or_default()
            .push(ChildLink {
                node_id,
                master_id,
                sequence,
            });
    }
    // Upstream reads children ORDER BY sequence ASC; node_id is the
    // deterministic tie-breaker (the raw snapshot follows canonical order).
    for links in children_by_father.values_mut() {
        links.sort_by_key(|link| (link.sequence, link.node_id));
    }

    let mut document = Document::with_storage_kind(StorageKind::Ctb);
    let mut visited: HashSet<NodeId> = HashSet::new();
    let mut content_cache: HashMap<i64, NodeContent> = HashMap::new();
    let mut stack: Vec<(NodeId, Vec<ChildLink>)> = vec![(
        NodeId::ROOT,
        children_by_father.get(&0).cloned().unwrap_or_default(),
    )];

    while let Some((parent, links)) = stack.pop() {
        let mut pending_children = Vec::new();
        for link in links {
            if !visited.insert(link.node_id) {
                return Err(StorageError::InvalidTree(format!(
                    "node {} appears more than once or forms a cycle",
                    link.node_id
                )));
            }
            let source_raw = link.master_id.unwrap_or(link.node_id).raw();
            let Some(&row_index) = node_rows.get(&source_raw) else {
                return Err(StorageError::MissingNode(source_raw));
            };
            let row = &raw.node.rows[row_index];
            let data = decode_node_data(raw, row);
            let content = if let Some(cached) = content_cache.get(&source_raw) {
                cached.clone()
            } else {
                let built = build_content(raw, row, source_raw)?;
                content_cache.insert(source_raw, built.clone());
                built
            };
            let entry = NodeEntry {
                data,
                content,
                shared_master_id: link.master_id,
            };
            document.tree.append_child(parent, link.node_id, entry)?;
            if let Some(children) = children_by_father.get(&link.node_id.raw()) {
                pending_children.push((link.node_id, children.clone()));
            }
        }
        for item in pending_children.into_iter().rev() {
            stack.push(item);
        }
    }

    let mut bookmarks = Vec::with_capacity(raw.bookmark.rows.len());
    for row in &raw.bookmark.rows {
        bookmarks.push(Bookmark::new(
            NodeId::new(cell_int(&raw.bookmark, row, "node_id")),
            cell_int(&raw.bookmark, row, "sequence"),
        ));
    }
    // Upstream reads bookmarks ORDER BY sequence ASC; tie-break by node_id for
    // deterministic model order (canonical dump sorts by node_id, sequence).
    bookmarks.sort_by_key(|bookmark| (bookmark.sequence, bookmark.node_id));
    document.bookmarks = bookmarks;
    Ok(document)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    use ct_core::{
        AnchorExpandedState, AnchorKind, AnchoredObject, Justification, NodeId, Rgb24, StorageKind,
        Weight,
    };
    use rusqlite::Connection;

    use super::{RawCell, StorageError, load_ctb};

    static NEXT_DB_ID: AtomicU64 = AtomicU64::new(0);

    fn fixture(name: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../ct-testkit/fixtures")
            .join(name)
    }

    struct TempDb {
        path: PathBuf,
        _guard: (),
    }

    impl Drop for TempDb {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.path);
        }
    }

    fn create_temp_db(sql: &str) -> TempDb {
        let id = NEXT_DB_ID.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("ct-storage-t12-{}-{id}.ctb", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let conn = Connection::open(&path).expect("open temp db");
        conn.execute_batch(sql).expect("create synthetic schema");
        TempDb { path, _guard: () }
    }

    const LEGACY_SCHEMA: &str = r#"
        CREATE TABLE node (
            node_id INTEGER UNIQUE, name TEXT, txt TEXT, syntax TEXT, tags TEXT,
            is_ro INTEGER, is_richtxt INTEGER, has_codebox INTEGER, has_table INTEGER,
            has_image INTEGER, level INTEGER
        );
        CREATE TABLE codebox (
            node_id INTEGER, offset INTEGER, justification TEXT, txt TEXT, syntax TEXT,
            width INTEGER, height INTEGER, is_width_pix INTEGER, do_highl_bra INTEGER,
            do_show_linenum INTEGER
        );
        CREATE TABLE grid (
            node_id INTEGER, offset INTEGER, justification TEXT, txt TEXT,
            col_min INTEGER, col_max INTEGER
        );
        CREATE TABLE image (
            node_id INTEGER, offset INTEGER, justification TEXT, anchor TEXT, png BLOB
        );
        CREATE TABLE children (node_id INTEGER UNIQUE, father_id INTEGER, sequence INTEGER);
        CREATE TABLE bookmark (node_id INTEGER UNIQUE, sequence INTEGER);
    "#;

    #[test]
    fn ctb_read_fixture_document_model() {
        let loaded = load_ctb(&fixture("test_документ.ctb")).expect("fixture loads");
        assert_eq!(loaded.document.storage_kind, Some(StorageKind::Ctb));
        assert!(loaded.schema.has_node_timestamps());
        assert!(loaded.schema.has_image_metadata());
        assert!(loaded.schema.has_children_master_id());
        assert_eq!(loaded.raw.node.rows.len(), 9);
        assert_eq!(loaded.raw.children.rows.len(), 10);
        assert_eq!(loaded.document.tree.len(), 10);
        assert_eq!(
            loaded
                .document
                .tree
                .children_of(NodeId::ROOT)
                .unwrap()
                .iter()
                .map(|id| id.raw())
                .collect::<Vec<_>>(),
            vec![1, 2, 4, 10, 5]
        );

        let node4 = loaded.document.node(NodeId::new(4)).unwrap();
        assert_eq!(node4.data.name, "d");
        assert_eq!(node4.data.syntax, "custom-colors");
        assert_eq!(node4.data.tags, "ciao");
        assert!(node4.data.is_readonly);
        assert_eq!(node4.data.custom_icon_id, 45);
        assert!(node4.data.is_bold);
        assert_eq!(
            node4.data.foreground_rgb24,
            Some(Rgb24::from_masked(0xFF_0000))
        );
        assert!(!node4.data.is_italic);
        assert!(!node4.data.is_underline);
        assert!(!node4.data.is_strikethrough);
        assert_eq!(node4.data.ts_creation, 1_565_002_032);
        assert_eq!(node4.data.ts_last_save, 0);
        // node4 is a rich-text node: the markup is parsed into blocks/spans, and
        // the plain text holds only the slot text (no XML markup).
        assert_eq!(node4.content.plain_text(), "second rich\n");
        assert_eq!(node4.content.blocks.len(), 1);
        assert_eq!(node4.content.blocks[0].spans.len(), 1);
        assert!(node4.content.blocks[0].spans[0].style.is_plain());

        let node6 = loaded.document.node(NodeId::new(6)).unwrap();
        assert!(node6.data.exclude_me_from_search);
        assert!(node6.data.exclude_children_from_search);
        let node8 = loaded.document.node(NodeId::new(8)).unwrap();
        assert!(node8.data.exclude_me_from_search);
        assert!(!node8.data.exclude_children_from_search);
        let node9 = loaded.document.node(NodeId::new(9)).unwrap();
        assert!(!node9.data.exclude_me_from_search);
        assert!(node9.data.exclude_children_from_search);

        let node5 = loaded.document.node(NodeId::new(5)).unwrap();
        assert_eq!(node5.content.anchors.len(), 7);
        assert_eq!(node5.content.plain_text().chars().count(), 201);
        assert!(node5.content.has_codebox());
        assert!(node5.content.has_table());
        assert!(node5.content.has_image());
        assert_eq!(
            node5
                .content
                .anchors
                .iter()
                .map(AnchoredObject::kind)
                .collect::<Vec<_>>(),
            vec![
                AnchorKind::CodeBox,
                AnchorKind::ImageAnchor,
                AnchorKind::TableHeavy,
                AnchorKind::TableLight,
                AnchorKind::ImagePng,
                AnchorKind::ImageEmbFile,
                AnchorKind::ImageLatex,
            ]
        );
        // §5.3 normalized offsets: raw 28,39,49,51,61,79,98 enumerated in the
        // merged (raw ASC, priority) order 0..6, O_k = R_k - k.
        assert_eq!(
            node5
                .content
                .anchors
                .iter()
                .map(AnchoredObject::char_offset)
                .collect::<Vec<_>>(),
            vec![28, 38, 47, 48, 57, 74, 92]
        );

        let AnchoredObject::CodeBox(codebox) = &node5.content.anchors[0] else {
            panic!("expected codebox");
        };
        assert_eq!(
            codebox.text,
            "def test_function:\n    print \"hi there йцукенгшщз\""
        );
        assert_eq!(codebox.syntax, "python");
        assert_eq!(codebox.width, 297);
        assert_eq!(codebox.height, 50);
        assert_eq!(codebox.justification, Justification::Left);
        assert!(codebox.width_in_pixels);
        assert!(codebox.highlight_brackets);
        assert!(!codebox.show_line_numbers);

        let AnchoredObject::ImageAnchor(anchor) = &node5.content.anchors[1] else {
            panic!("expected image anchor");
        };
        assert_eq!(anchor.anchor_name, "йцукенгшщз");
        assert_eq!(anchor.state, AnchorExpandedState::None);

        let AnchoredObject::TableHeavy(heavy) = &node5.content.anchors[2] else {
            panic!("expected heavy table");
        };
        assert!(heavy.text.contains("col_widths=\"105,75\""));
        assert!(!heavy.text.contains("is_light=\"1\""));
        assert_eq!((heavy.col_min, heavy.col_max), (60, 60));
        let AnchoredObject::TableLight(light) = &node5.content.anchors[3] else {
            panic!("expected light table");
        };
        assert!(light.text.contains("is_light=\"1\""));
        assert_eq!(light.justification, Justification::Left);

        let AnchoredObject::ImagePng(png) = &node5.content.anchors[4] else {
            panic!("expected png");
        };
        assert_eq!(png.png.len(), 2870);
        assert_eq!(png.link, "webs http://www.ansa.it");

        let AnchoredObject::ImageEmbFile(embfile) = &node5.content.anchors[5] else {
            panic!("expected embedded file");
        };
        assert_eq!(embfile.file_name, "йцукенгшщз.txt");
        assert_eq!(embfile.blob.len(), 21);
        assert_eq!(embfile.time, 1_565_442_560);

        let AnchoredObject::ImageLatex(latex) = &node5.content.anchors[6] else {
            panic!("expected latex");
        };
        assert_eq!(
            latex.latex,
            "\\documentclass{article}\n\\pagestyle{empty}\n\\begin{document}\n$a^2+b^2=c^2$\n\\end{document}"
        );

        let shared = loaded.document.node(NodeId::new(10)).unwrap();
        assert_eq!(shared.shared_master_id, Some(NodeId::new(5)));
        assert_eq!(shared.data, node5.data);
        assert_eq!(shared.content, node5.content);
        let shared_raw = loaded
            .raw
            .children
            .rows
            .iter()
            .find(|row| row[0] == RawCell::Integer(10))
            .expect("shared children row");
        assert_eq!(shared_raw[3], RawCell::Integer(5));

        assert_eq!(
            loaded
                .document
                .bookmarks
                .iter()
                .map(|bookmark| (bookmark.node_id.raw(), bookmark.sequence))
                .collect::<Vec<_>>(),
            vec![(1, 1), (2, 2)]
        );
    }

    #[test]
    fn ctb_read_legacy_mimetype_fixture() {
        let loaded = load_ctb(&fixture("mimetype_ctb.ctb")).expect("legacy fixture loads");
        assert!(loaded.schema.has_node_timestamps());
        assert!(loaded.schema.has_image_metadata());
        assert!(!loaded.schema.has_children_master_id());
        assert_eq!(loaded.raw.node.rows.len(), 5);
        assert_eq!(loaded.raw.children.columns.len(), 3);
        assert_eq!(loaded.document.tree.len(), 5);
        assert_eq!(
            loaded
                .document
                .tree
                .children_of(NodeId::ROOT)
                .unwrap()
                .iter()
                .map(|id| id.raw())
                .collect::<Vec<_>>(),
            vec![1, 2, 4, 5]
        );
        let node1 = loaded.document.node(NodeId::new(1)).unwrap();
        assert_eq!(node1.data.ts_creation, 1_564_836_930);
        assert_eq!(node1.data.ts_last_save, 1_565_440_047);
        let node5 = loaded.document.node(NodeId::new(5)).unwrap();
        assert_eq!(node5.data.ts_creation, 1_565_008_774);
        assert_eq!(node5.data.ts_last_save, 1_565_539_891);
        assert_eq!(node5.content.anchors.len(), 5);
        let AnchoredObject::ImageEmbFile(embfile) = &node5.content.anchors[4] else {
            panic!("expected embedded file");
        };
        assert_eq!(embfile.time, 1_565_442_560);
        assert!(
            loaded
                .document
                .tree
                .nodes()
                .all(|(_, entry)| entry.shared_master_id.is_none())
        );
    }

    #[test]
    fn ctb_read_legacy_missing_columns_default_in_memory() {
        let db = create_temp_db(&format!(
            "{LEGACY_SCHEMA}
            INSERT INTO node VALUES(1, 'old', 'anchor text long enough', 'plain-text', 't', 0, 0, 0, 0, 1, 0);
            INSERT INTO image VALUES(1, 3, '', '', X'89504E47');
            INSERT INTO children VALUES(1, 0, 1);
            INSERT INTO bookmark VALUES(1, 1);"
        ));
        let loaded = load_ctb(&db.path).expect("legacy db loads");
        assert!(!loaded.schema.has_node_timestamps());
        assert!(!loaded.schema.has_image_metadata());
        assert!(!loaded.schema.has_children_master_id());
        let node = loaded.document.node(NodeId::new(1)).unwrap();
        assert_eq!(node.data.ts_creation, 0);
        assert_eq!(node.data.ts_last_save, 0);
        assert_eq!(node.shared_master_id, None);
        let AnchoredObject::ImagePng(png) = &node.content.anchors[0] else {
            panic!("expected png with default filename/link");
        };
        assert_eq!(png.png, vec![0x89, 0x50, 0x4E, 0x47]);
        assert_eq!(png.link, "");
        assert_eq!(node.content.anchors[0].char_offset(), 3);
    }

    #[test]
    fn ctb_read_image_classification_header_state_and_numeric_text_time() {
        let db = create_temp_db(&format!(
            "{LEGACY_SCHEMA}
            INSERT INTO node VALUES(1, 'n', '0123456789012345678901234567890123456789', 'plain-text', '', 0, 0, 1, 1, 1, 0);
            INSERT INTO children VALUES(1, 0, 1);"
        ));
        // The legacy schema has only 5 image columns; add filename/link/time to
        // exercise TEXT time and filename classification in the same table.
        {
            let conn = Connection::open(&db.path).unwrap();
            conn.execute_batch(
                "ALTER TABLE image ADD COLUMN filename TEXT;
                 ALTER TABLE image ADD COLUMN link TEXT;
                 ALTER TABLE image ADD COLUMN time TEXT;
                 INSERT INTO image (node_id, offset, justification, anchor, png, filename, link, time) VALUES
                    (1, 1, '', 'h1-1', NULL, '', '', ''),
                    (1, 2, 'center', 'h6-007', NULL, '', 'state:coll', ''),
                    (1, 3, 'right', 'not-header', NULL, '', 'state:coll', ''),
                    (1, 4, '', '', X'5C616C706861', '__ct_special.tex', '', ''),
                    (1, 5, '', '', X'656D626564646564', 'x.txt', '', '1565442560'),
                    (1, 6, '', '', X'504E47', 'y.bin', '', '1565442560.9');
                 INSERT INTO codebox VALUES(1, 7, '', 'code', 'c', 10, 20, 0, 1, 0);
                 INSERT INTO grid VALUES(1, 8, 'fill', '<table is_light=''1''><row><cell>x</cell></row></table>', 40, 80);",
            )
            .unwrap();
        }
        let loaded = load_ctb(&db.path).expect("synthetic image db loads");
        let node = loaded.document.node(NodeId::new(1)).unwrap();
        assert_eq!(node.content.anchors.len(), 8);
        assert_eq!(
            node.content
                .anchors
                .iter()
                .map(AnchoredObject::kind)
                .collect::<Vec<_>>(),
            vec![
                AnchorKind::ImageAnchor,
                AnchorKind::ImageAnchor,
                AnchorKind::ImageAnchor,
                AnchorKind::ImageLatex,
                AnchorKind::ImageEmbFile,
                AnchorKind::ImageEmbFile,
                AnchorKind::CodeBox,
                AnchorKind::TableLight,
            ]
        );
        let AnchoredObject::ImageAnchor(expanded) = &node.content.anchors[0] else {
            panic!();
        };
        assert_eq!(expanded.state, AnchorExpandedState::Expanded);
        let AnchoredObject::ImageAnchor(collapsed) = &node.content.anchors[1] else {
            panic!();
        };
        assert_eq!(collapsed.state, AnchorExpandedState::Collapsed);
        let AnchoredObject::ImageAnchor(non_header) = &node.content.anchors[2] else {
            panic!();
        };
        assert_eq!(non_header.state, AnchorExpandedState::None);
        let AnchoredObject::ImageLatex(latex) = &node.content.anchors[3] else {
            panic!();
        };
        assert_eq!(latex.latex, "\\alpha");
        let AnchoredObject::ImageEmbFile(first_file) = &node.content.anchors[4] else {
            panic!();
        };
        assert_eq!(first_file.time, 1_565_442_560);
        let AnchoredObject::ImageEmbFile(second_file) = &node.content.anchors[5] else {
            panic!();
        };
        assert_eq!(second_file.time, 1_565_442_560);
        let AnchoredObject::CodeBox(codebox) = &node.content.anchors[6] else {
            panic!();
        };
        assert_eq!(codebox.justification, Justification::Left);
        assert!(!codebox.width_in_pixels);
        assert!(codebox.highlight_brackets);
        assert!(!codebox.show_line_numbers);
        let AnchoredObject::TableLight(table) = &node.content.anchors[7] else {
            panic!();
        };
        assert_eq!(table.justification, Justification::Fill);
        assert_eq!((table.col_min, table.col_max), (40, 80));
    }

    #[test]
    fn ctb_read_rejects_missing_required_column_and_corrupt_file() {
        let db = create_temp_db(
            "CREATE TABLE node (node_id INTEGER, name TEXT);
             CREATE TABLE codebox (node_id INTEGER);
             CREATE TABLE grid (node_id INTEGER);
             CREATE TABLE image (node_id INTEGER);
             CREATE TABLE children (node_id INTEGER);
             CREATE TABLE bookmark (node_id INTEGER);",
        );
        let err = load_ctb(&db.path).expect_err("incomplete schema must fail");
        assert!(matches!(
            err,
            StorageError::MissingColumn {
                table: "node",
                column: "txt"
            }
        ));

        let bad_id = NEXT_DB_ID.fetch_add(1, Ordering::Relaxed);
        let bad_path = std::env::temp_dir().join(format!(
            "ct-storage-t12-corrupt-{}-{bad_id}.ctb",
            std::process::id()
        ));
        std::fs::write(&bad_path, b"this is not a sqlite database").unwrap();
        let err = load_ctb(&bad_path).expect_err("non-sqlite file must fail");
        let _ = std::fs::remove_file(&bad_path);
        assert!(matches!(err, StorageError::Sqlite(_)));
    }

    #[test]
    fn ctb_read_rejects_duplicate_tree_node() {
        let schema = LEGACY_SCHEMA.replace(
            "CREATE TABLE children (node_id INTEGER UNIQUE, father_id INTEGER, sequence INTEGER);",
            "CREATE TABLE children (node_id INTEGER, father_id INTEGER, sequence INTEGER);",
        );
        let db = create_temp_db(&format!(
            "{schema}
            INSERT INTO node VALUES(1, 'n', 'text', 'plain-text', '', 0, 0, 0, 0, 0, 0);
            INSERT INTO children VALUES(1, 0, 1);
            INSERT INTO children VALUES(1, 0, 2);"
        ));
        let err = load_ctb(&db.path).expect_err("duplicate tree node must fail");
        assert!(matches!(err, StorageError::InvalidTree(_)));
    }

    #[test]
    fn ctb_read_rejects_missing_master_and_out_of_range_anchor() {
        let db = create_temp_db(&format!(
            "{LEGACY_SCHEMA}
            INSERT INTO node VALUES(1, 'n', 'short', 'plain-text', '', 0, 0, 0, 0, 0, 0);
            INSERT INTO children VALUES(1, 0, 1);
            INSERT INTO children VALUES(2, 0, 2);"
        ));
        // Legacy children lacks master_id; add it for this check.
        {
            let conn = Connection::open(&db.path).unwrap();
            conn.execute_batch(
                "ALTER TABLE children ADD COLUMN master_id INTEGER;
                 UPDATE children SET master_id = 99 WHERE node_id = 2;",
            )
            .unwrap();
        }
        let err = load_ctb(&db.path).expect_err("missing master row must fail");
        assert!(matches!(err, StorageError::MissingNode(99)));

        let db2 = create_temp_db(&format!(
            "{LEGACY_SCHEMA}
            INSERT INTO node VALUES(1, 'n', 'short', 'plain-text', '', 0, 0, 1, 0, 0, 0);
            INSERT INTO children VALUES(1, 0, 1);
            INSERT INTO codebox VALUES(1, 99, '', 'x', 'c', 1, 1, 0, 0, 0);"
        ));
        let err = load_ctb(&db2.path).expect_err("out-of-range anchor must fail");
        assert!(matches!(
            err,
            StorageError::InvalidAnchorOffset {
                node_id: 1,
                offset: 99,
                text_len: 5
            }
        ));
    }

    #[test]
    fn ctb_read_open_is_read_only_and_does_not_alter_legacy_schema() {
        let db = create_temp_db(&format!(
            "{LEGACY_SCHEMA}
            INSERT INTO node VALUES(1, 'n', 'text', 'plain-text', '', 0, 0, 0, 0, 0, 0);
            INSERT INTO children VALUES(1, 0, 1);"
        ));
        let connector = Connection::open(&db.path).unwrap();
        let before: Vec<(String, String, String)> = connector
            .prepare("SELECT name, type, COALESCE(sql, '') FROM sqlite_master ORDER BY name")
            .unwrap()
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        drop(connector);
        let _ = load_ctb(&db.path).expect("load succeeds");
        let after_conn = Connection::open(&db.path).unwrap();
        let after: Vec<(String, String, String)> = after_conn
            .prepare("SELECT name, type, COALESCE(sql, '') FROM sqlite_master ORDER BY name")
            .unwrap()
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        assert_eq!(before, after, "read-only load must not run _fix_db_tables");
    }

    #[test]
    fn ctb_read_rich_text_markup_parsed_into_blocks() {
        let db = create_temp_db(&format!(
            "{LEGACY_SCHEMA}
            INSERT INTO node VALUES(1, 'n', '<?xml version=\"1.0\" encoding=\"UTF-8\"?><node><rich_text weight=\"heavy\">a &lt; b &amp; \"x\"</rich_text><rich_text>\nsecond</rich_text></node>', 'custom-colors', '', 0, 0, 0, 0, 0, 0);
            INSERT INTO children VALUES(1, 0, 1);"
        ));
        let loaded = load_ctb(&db.path).expect("rich-text db loads");
        let node = loaded.document.node(NodeId::new(1)).unwrap();
        assert_eq!(node.content.plain_text(), "a < b & \"x\"\nsecond");
        assert_eq!(node.content.blocks.len(), 2);
        let first = &node.content.blocks[0].spans[0];
        assert_eq!(first.text, "a < b & \"x\"");
        assert_eq!(first.style.weight, Some(Weight::Heavy));
        let last = node.content.blocks.last().unwrap().spans.last().unwrap();
        assert_eq!(last.text, "second");
        assert!(last.style.is_plain());
    }

    #[test]
    fn ctb_read_anchor_same_offset_priority_tiebreak() {
        let db = create_temp_db(&format!(
            "{LEGACY_SCHEMA}
            INSERT INTO node VALUES(1, 'n', '0123456789', 'plain-text', '', 0, 0, 1, 1, 1, 0);
            INSERT INTO children VALUES(1, 0, 1);
            INSERT INTO codebox VALUES(1, 5, '', 'cb', 'c', 1, 1, 0, 0, 0);
            INSERT INTO grid VALUES(1, 5, '', '<table/>', 60, 60);
            INSERT INTO image VALUES(1, 5, '', '', X'010203');"
        ));
        let loaded = load_ctb(&db.path).expect("tie-break db loads");
        let node = loaded.document.node(NodeId::new(1)).unwrap();
        // Priority enumeration: codebox k0, grid k1, image k2, so O = 5, 4, 3.
        // The final anchor order is O ASC: image 3, grid 4, codebox 5.
        let by_kind: Vec<(AnchorKind, usize)> = node
            .content
            .anchors
            .iter()
            .map(|anchor| (anchor.kind(), anchor.char_offset()))
            .collect();
        assert_eq!(
            by_kind,
            vec![
                (AnchorKind::ImagePng, 3),
                (AnchorKind::TableHeavy, 4),
                (AnchorKind::CodeBox, 5),
            ]
        );
    }

    #[test]
    fn ctb_read_negative_offset_rejected() {
        let db = create_temp_db(&format!(
            "{LEGACY_SCHEMA}
            INSERT INTO node VALUES(1, 'n', 'text', 'plain-text', '', 0, 0, 0, 0, 1, 0);
            INSERT INTO children VALUES(1, 0, 1);
            INSERT INTO image VALUES(1, -1, '', '', X'010203');"
        ));
        let err = load_ctb(&db.path).expect_err("negative offset must fail");
        assert!(matches!(
            err,
            StorageError::InvalidAnchorOffset {
                node_id: 1,
                offset: -1,
                text_len: 4
            }
        ));
    }

    #[test]
    fn ctb_read_normalized_out_of_range_rejected() {
        let db = create_temp_db(&format!(
            "{LEGACY_SCHEMA}
            INSERT INTO node VALUES(1, 'n', 'short', 'plain-text', '', 0, 0, 1, 0, 0, 0);
            INSERT INTO children VALUES(1, 0, 1);
            INSERT INTO codebox VALUES(1, 5, '', 'cb', 'c', 1, 1, 0, 0, 0);
            INSERT INTO codebox VALUES(1, 7, '', 'cb2', 'c', 1, 1, 0, 0, 0);"
        ));
        let err = load_ctb(&db.path).expect_err("normalized offset out of range must fail");
        assert!(matches!(
            err,
            StorageError::InvalidAnchorOffset {
                node_id: 1,
                offset: 6,
                text_len: 5
            }
        ));
    }

    #[test]
    fn ctb_read_corrupt_markup_reports_markup() {
        let db = create_temp_db(&format!(
            "{LEGACY_SCHEMA}
            INSERT INTO node VALUES(1, 'n', '<node><rich_text>oops < unclosed</node>', 'custom-colors', '', 0, 0, 0, 0, 0, 0);
            INSERT INTO children VALUES(1, 0, 1);"
        ));
        let err = load_ctb(&db.path).expect_err("corrupt markup must fail");
        assert!(matches!(err, StorageError::Markup(_)));
    }

    #[test]
    fn ctb_read_empty_rich_plain_and_empty_nodes() {
        let db = create_temp_db(&format!(
            "{LEGACY_SCHEMA}
            INSERT INTO node VALUES(1, 'rich-empty', '', 'custom-colors', '', 0, 0, 0, 0, 0, 0);
            INSERT INTO node VALUES(2, 'plain', 'hello', 'plain-text', '', 0, 0, 0, 0, 0, 0);
            INSERT INTO node VALUES(3, 'plain-empty', '', 'plain-text', '', 0, 0, 0, 0, 0, 0);
            INSERT INTO children VALUES(1, 0, 1);
            INSERT INTO children VALUES(2, 0, 2);
            INSERT INTO children VALUES(3, 0, 3);"
        ));
        let loaded = load_ctb(&db.path).expect("empty content db loads");
        let rich_empty = loaded.document.node(NodeId::new(1)).unwrap();
        assert!(rich_empty.content.blocks.is_empty());
        assert_eq!(rich_empty.content.plain_text(), "");
        let plain = loaded.document.node(NodeId::new(2)).unwrap();
        assert_eq!(plain.content.plain_text(), "hello");
        assert_eq!(plain.content.blocks.len(), 1);
        let plain_empty = loaded.document.node(NodeId::new(3)).unwrap();
        assert!(plain_empty.content.blocks.is_empty());
        assert_eq!(plain_empty.content.plain_text(), "");
    }
}

//! Pure table-grid model for T5.7 table editing (spec `docs/rust/spec/table-edit.md`).
//!
//! This module is the headless, GPUI-free layer: it parses the persisted
//! `<table ...>...</table>` XML snippet into a rectangular plain-text grid,
//! serializes it back, and implements cell navigation plus row/column and
//! column-width operations. No GPUI view, no process, no network, no file
//! access; GPUI types never leak into `ct-core`.
//!
//! Upstream round-trip convention (spec §10.2, `ct_storage_xml.cc:660-661,
//! 860-866`): the header row (`rows[0]` in memory) is serialized as the last
//! `<row>`; on parse the last row is moved back to the header position. The
//! parse/serialize pair must stay consistent, otherwise the header and the
//! first data row swap after a round-trip.
//!
//! Transaction grouping (`Atomic` user action) and save-needed flags are
//! owned by the T5.2 txn layer; this module only reports changed/unchanged
//! ([`TableEditError`] aside, no undo state here).

#![forbid(unsafe_code)]

use std::error::Error;
use std::fmt;

/// Default column width in pixels (`table_col_width`, spec §7.1).
pub const DEFAULT_COL_WIDTH: i32 = 60;

/// Cell count threshold above which a new table is created as light
/// (`table_cells_go_light`, default 25, spec §2.1).
pub const LIGHT_THRESHOLD: usize = 25;

/// Row/column position inside the grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CellPos {
    pub row: usize,
    pub col: usize,
}

impl CellPos {
    pub fn new(row: usize, col: usize) -> Self {
        Self { row, col }
    }
}

/// Navigation direction (spec §5.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavDir {
    /// Tab: next cell, row-major.
    Next,
    /// Shift+Tab: previous cell, row-major.
    Prev,
    /// Ctrl+\ : move one row up, same column.
    UpSameCol,
    /// Alt+Ctrl+\ : move one row down, same column.
    DownSameCol,
    /// Heavy-only: one column left.
    Left,
    /// Heavy-only: one column right.
    Right,
    /// Heavy-only: one row up, same column.
    Up,
    /// Heavy-only: one row down, same column.
    Down,
}

/// Errors raised by table editing operations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TableEditError {
    /// Row/column/cell index outside the current grid.
    OutOfRange,
    /// The host node is read-only; the mutation was rejected.
    ReadOnly,
    /// The persisted snippet cannot be parsed into a grid.
    InvalidGrid(String),
}

impl fmt::Display for TableEditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OutOfRange => write!(f, "table index out of range"),
            Self::ReadOnly => write!(f, "node is read-only"),
            Self::InvalidGrid(reason) => write!(f, "invalid table snippet: {reason}"),
        }
    }
}

impl Error for TableEditError {}

/// Parsed plain-text grid plus column sizing hints (spec §3.2).
///
/// Invariants (spec §3.3):
/// 1. Every row has the same length as the column count; missing cells are `""`.
/// 2. `col_widths.len() == columns`; `0` means "use the default width".
/// 3. `rows[0]` is always the header row.
/// 4. Cell content is plain UTF-8 text; no inline styles are kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableGrid {
    /// Rows; `rows[0]` is the header.
    pub rows: Vec<Vec<String>>,
    /// Per-column width; `0` is the default-width placeholder.
    pub col_widths: Vec<i32>,
    pub col_min: i32,
    pub col_max: i32,
    /// Heavy/light variant, carried by the enclosing core anchor variant
    /// (`TableHeavy` / `TableLight`), not recomputed from the cell count here.
    pub is_light: bool,
    /// Default column width (configuration `table_col_width`).
    pub col_default: i32,
}

impl TableGrid {
    /// Build an empty grid with `rows` header/data rows and `cols` columns.
    pub fn empty(rows: usize, cols: usize, is_light: bool, col_default: i32) -> Self {
        let mut grid_rows = Vec::with_capacity(rows.max(1));
        for _ in 0..rows.max(1) {
            grid_rows.push(vec![String::new(); cols]);
        }
        Self {
            rows: grid_rows,
            col_widths: vec![0; cols],
            col_min: col_default,
            col_max: col_default,
            is_light,
            col_default,
        }
    }

    /// Upstream heavy/light decision for a freshly created table:
    /// `rows * cols > LIGHT_THRESHOLD` → light (spec §2.1).
    #[must_use]
    pub fn is_light_for(rows: usize, cols: usize) -> bool {
        rows * cols > LIGHT_THRESHOLD
    }

    /// Parse a persisted `<table>` snippet.
    ///
    /// Fails when the snippet carries no row/cell content; malformed input
    /// never panics (spec E19).
    pub fn parse(text: &str) -> Result<Self, TableEditError> {
        let open_tag = opening_tag(text)
            .ok_or_else(|| TableEditError::InvalidGrid("missing <table> opening tag".to_owned()))?;
        let col_min = parse_int_attr(open_tag, "col_min").unwrap_or(DEFAULT_COL_WIDTH);
        let col_max = parse_int_attr(open_tag, "col_max").unwrap_or(DEFAULT_COL_WIDTH);
        let is_light = parse_bool_attr(open_tag, "is_light");
        let col_widths_raw = parse_int_list_attr(open_tag, "col_widths");

        let mut rows: Vec<Vec<String>> = Vec::new();
        for row_chunk in split_blocks(text, "row") {
            let mut cells = Vec::new();
            for cell_chunk in split_blocks(row_chunk, "cell") {
                cells.push(unescape(inner_text(cell_chunk)));
            }
            if cells.is_empty() {
                cells.push(String::new());
            }
            rows.push(cells);
        }
        if rows.is_empty() {
            return Err(TableEditError::InvalidGrid("no <row> blocks".to_owned()));
        }

        let cols = rows.iter().map(Vec::len).max().unwrap_or(0);
        if cols == 0 {
            return Err(TableEditError::InvalidGrid("no <cell> blocks".to_owned()));
        }
        for row in &mut rows {
            row.resize(cols, String::new());
        }

        // Upstream read path: last persisted row is the header, move it back
        // to position 0 (ct_storage_xml.cc:660-661).
        let Some(header) = rows.pop() else {
            return Err(TableEditError::InvalidGrid("no <row> blocks".to_owned()));
        };
        rows.insert(0, header);

        let mut col_widths = col_widths_raw;
        col_widths.resize(cols, 0);
        for width in &mut col_widths {
            if *width < 0 {
                *width = 0;
            }
        }

        Ok(Self {
            rows,
            col_widths,
            col_min,
            col_max,
            is_light,
            col_default: DEFAULT_COL_WIDTH,
        })
    }

    /// Serialize the grid back to a persisted `<table>` snippet.
    ///
    /// The header row is emitted last (spec §10.2); `char_offset` and
    /// `justification` are placeholders maintained by the T5.1 bridge on
    /// write-back (spec §10.3).
    #[must_use]
    pub fn to_xml(&self) -> String {
        let cols = self.num_columns();
        let widths = self
            .col_widths
            .iter()
            .map(|w| w.to_string())
            .collect::<Vec<_>>()
            .join(",");
        let mut out = String::new();
        out.push_str("<table char_offset=\"0\" justification=\"left\"");
        out.push_str(&format!(" col_min=\"{}\"", self.col_min));
        out.push_str(&format!(" col_max=\"{}\"", self.col_max));
        out.push_str(&format!(" col_widths=\"{widths}\""));
        if self.is_light {
            out.push_str(" is_light=\"1\"");
        }
        out.push('>');

        // Data rows first, header last (ct_storage_xml.cc:860-866).
        for row in self.rows.iter().skip(1) {
            push_row(&mut out, row, cols);
        }
        if let Some(header) = self.rows.first() {
            push_row(&mut out, header, cols);
        }
        out.push_str("</table>");
        out
    }

    #[must_use]
    pub fn num_rows(&self) -> usize {
        self.rows.len()
    }

    #[must_use]
    pub fn num_columns(&self) -> usize {
        self.cols()
    }

    #[must_use]
    fn cols(&self) -> usize {
        self.rows.first().map(Vec::len).unwrap_or(0)
    }

    #[must_use]
    pub fn cell(&self, row: usize, col: usize) -> Option<&str> {
        self.rows
            .get(row)
            .and_then(|r| r.get(col))
            .map(String::as_str)
    }

    /// Resolve a column width: `0` resolves to the default width (spec §2.3).
    #[must_use]
    pub fn get_col_width(&self, col: usize) -> i32 {
        match self.col_widths.get(col) {
            Some(0) | None => self.col_default,
            Some(&w) => w,
        }
    }

    /// Replace a cell's text. Returns `Ok(true)` when the value actually
    /// changed; `Ok(false)` for an identical value (no save-needed flag,
    /// spec E16).
    pub fn set_cell(
        &mut self,
        row: usize,
        col: usize,
        text: String,
    ) -> Result<bool, TableEditError> {
        let current = self
            .rows
            .get_mut(row)
            .and_then(|r| r.get_mut(col))
            .ok_or(TableEditError::OutOfRange)?;
        if current == &text {
            return Ok(false);
        }
        *current = text;
        Ok(true)
    }

    /// Insert a new empty row (or one with supplied cells) after `after_row`.
    ///
    /// `after_row == num_rows()` appends at the end. Supplied cells are
    /// padded/truncated to the column count.
    pub fn row_add(
        &mut self,
        after_row: usize,
        cells: Option<Vec<String>>,
    ) -> Result<(), TableEditError> {
        if after_row > self.num_rows() {
            return Err(TableEditError::OutOfRange);
        }
        let cols = self.cols();
        let mut row = cells.unwrap_or_default();
        row.resize(cols, String::new());
        let insert_at = (after_row + 1).min(self.num_rows());
        self.rows.insert(insert_at, row);
        Ok(())
    }

    /// Delete a row. The grid must keep at least one row; deleting the header
    /// promotes the next row to header (spec §2.3, E12).
    pub fn row_delete(&mut self, row: usize) -> Result<(), TableEditError> {
        if self.num_rows() <= 1 {
            return Err(TableEditError::OutOfRange);
        }
        if row >= self.num_rows() {
            return Err(TableEditError::OutOfRange);
        }
        self.rows.remove(row);
        Ok(())
    }

    /// Swap a row with the one above it. Row 0 cannot move up.
    pub fn row_move_up(&mut self, row: usize) -> Result<(), TableEditError> {
        if row == 0 || row >= self.num_rows() {
            return Err(TableEditError::OutOfRange);
        }
        self.rows.swap(row - 1, row);
        Ok(())
    }

    /// Insert an empty column after `after_col`; `after_col == num_columns()`
    /// appends at the end. The new column width is the default placeholder `0`.
    pub fn column_add(
        &mut self,
        after_col: usize,
        cells: Option<Vec<String>>,
    ) -> Result<(), TableEditError> {
        if after_col > self.num_columns() {
            return Err(TableEditError::OutOfRange);
        }
        let cells = cells.unwrap_or_default();
        let insert_at = (after_col + 1).min(self.num_columns());
        for (r, row) in self.rows.iter_mut().enumerate() {
            let value = cells.get(r).cloned().unwrap_or_default();
            row.insert(insert_at, value);
        }
        self.col_widths.insert(insert_at, 0);
        Ok(())
    }

    /// Delete a whole column. A single-column grid is protected.
    pub fn column_delete(&mut self, col: usize) -> Result<(), TableEditError> {
        if self.num_columns() <= 1 {
            return Err(TableEditError::OutOfRange);
        }
        if col >= self.num_columns() {
            return Err(TableEditError::OutOfRange);
        }
        for row in &mut self.rows {
            row.remove(col);
        }
        self.col_widths.remove(col);
        Ok(())
    }

    /// Swap a column with the one to its left. Column 0 cannot move left.
    pub fn column_move_left(&mut self, col: usize) -> Result<(), TableEditError> {
        if col == 0 || col >= self.num_columns() {
            return Err(TableEditError::OutOfRange);
        }
        for row in &mut self.rows {
            row.swap(col - 1, col);
        }
        self.col_widths.swap(col - 1, col);
        Ok(())
    }

    /// Swap a column with the one to its right. The last column cannot move right.
    pub fn column_move_right(&mut self, col: usize) -> Result<(), TableEditError> {
        if col + 1 >= self.num_columns() {
            return Err(TableEditError::OutOfRange);
        }
        for row in &mut self.rows {
            row.swap(col, col + 1);
        }
        self.col_widths.swap(col, col + 1);
        Ok(())
    }

    /// Set a column width (`None` = current column). Negative values clamp to
    /// the `0` default-width placeholder.
    pub fn set_col_width(&mut self, width: i32, col: Option<usize>) {
        let Some(col) = col else { return };
        if col >= self.num_columns() {
            return;
        }
        self.col_widths[col] = width.max(0);
    }

    /// Change the default column width.
    pub fn set_col_width_default(&mut self, width: i32) {
        self.col_default = width.max(0);
    }

    /// Resolve a navigation target (spec §5).
    ///
    /// Heavy/light difference: cross-cell arrow keys (`Left/Right/Up/Down`)
    /// only move in heavy tables; light entries return `None`. `Next/Prev`
    /// and the same-column `Up/Down` work in both. An out-of-range target
    /// returns `None`; the caller adds a row before relocating (spec §5.2).
    #[must_use]
    pub fn navigate(&self, from: CellPos, dir: NavDir) -> Option<CellPos> {
        let rows = self.num_rows();
        let cols = self.num_columns();
        if from.row >= rows || from.col >= cols {
            return None;
        }
        let index = from.row * cols + from.col;
        match dir {
            NavDir::Next => {
                let next = index + 1;
                if next < rows * cols {
                    Some(CellPos::new(next / cols, next % cols))
                } else {
                    None
                }
            }
            NavDir::Prev => {
                if index == 0 {
                    None
                } else {
                    let prev = index - 1;
                    Some(CellPos::new(prev / cols, prev % cols))
                }
            }
            NavDir::UpSameCol => {
                if from.row > 0 {
                    Some(CellPos::new(from.row - 1, from.col))
                } else {
                    None
                }
            }
            NavDir::DownSameCol => {
                if from.row + 1 < rows {
                    Some(CellPos::new(from.row + 1, from.col))
                } else {
                    None
                }
            }
            NavDir::Left | NavDir::Right | NavDir::Up | NavDir::Down => {
                if self.is_light {
                    return None;
                }
                match dir {
                    NavDir::Left => (from.col > 0).then(|| CellPos::new(from.row, from.col - 1)),
                    NavDir::Right => {
                        (from.col + 1 < cols).then(|| CellPos::new(from.row, from.col + 1))
                    }
                    NavDir::Up => (from.row > 0).then(|| CellPos::new(from.row - 1, from.col)),
                    NavDir::Down => {
                        (from.row + 1 < rows).then(|| CellPos::new(from.row + 1, from.col))
                    }
                    NavDir::Next | NavDir::Prev | NavDir::UpSameCol | NavDir::DownSameCol => None,
                }
            }
        }
    }
}

fn push_row(out: &mut String, row: &[String], cols: usize) {
    out.push_str("<row>");
    for c in 0..cols {
        out.push_str("<cell>");
        if let Some(cell) = row.get(c) {
            out.push_str(&escape(cell));
        }
        out.push_str("</cell>");
    }
    out.push_str("</row>");
}

/// Escape the five standard XML entities for persisted cell text.
fn escape(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// Reverse of [`escape`] for persisted cell text.
fn unescape(input: String) -> String {
    input
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

/// Strip inner tags from a cell chunk, leaving visible text.
fn inner_text(chunk: &str) -> String {
    let mut out = String::with_capacity(chunk.len());
    let mut in_tag = false;
    for ch in chunk.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out
}

fn opening_tag(text: &str) -> Option<&str> {
    let start = text.find("<table")?;
    let end = text[start..].find('>')? + start;
    Some(&text[start..end])
}

fn xml_attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let needle = format!("{name}=\"");
    let start = tag.find(&needle)? + needle.len();
    let end = tag[start..].find('"')? + start;
    Some(&tag[start..end])
}

fn parse_int_attr(tag: &str, name: &str) -> Option<i32> {
    xml_attr(tag, name)?.trim().parse::<i32>().ok()
}

fn parse_int_list_attr(tag: &str, name: &str) -> Vec<i32> {
    xml_attr(tag, name)
        .map(|value| {
            value
                .split(',')
                .filter_map(|token| token.trim().parse::<i32>().ok())
                .collect()
        })
        .unwrap_or_default()
}

fn parse_bool_attr(tag: &str, name: &str) -> bool {
    xml_attr(tag, name)
        .map(|value| {
            let v = value.trim().to_ascii_lowercase();
            matches!(v.as_str(), "1" | "true" | "yes" | "on")
        })
        .unwrap_or(false)
}

/// Split the content between `<tag …>` and `</tag>` blocks.
fn split_blocks<'a>(text: &'a str, tag: &str) -> Vec<&'a str> {
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let mut blocks = Vec::new();
    let mut rest = text;
    while let Some(open_pos) = rest.find(&open) {
        let after_open = &rest[open_pos..];
        let Some(tag_end) = after_open.find('>') else {
            break;
        };
        let body_start = tag_end + 1;
        let Some(close_pos) = after_open.find(&close) else {
            break;
        };
        blocks.push(&after_open[body_start..close_pos]);
        rest = &after_open[close_pos + close.len()..];
    }
    blocks
}

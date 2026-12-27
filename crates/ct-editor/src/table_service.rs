//! T5.7 table editing service: the bridge-facing wrapper around [`TableGrid`].
//!
//! Spec: `docs/rust/spec/table-edit.md` v1.0. This layer owns:
//! * the read-only gate (node readonly bit arrives from the T5.1 bridge,
//!   spec §13 A3);
//! * the dirty/changed flag per user action (spec §4.3);
//! * snippet round-trip between the core `Table.text` payload and the grid.
//!
//! Transaction grouping (one `Atomic` user action per explicit row/column/
//! cell operation) and save-needed propagation are owned by the T5.2 txn
//! layer. The service does not keep undo history; every mutation it performs
//! maps to one [`TableChange`] the txn layer can wrap (`[T5.2-ALIGN]`).
//!
//! The host-facing access trait ([`TableHost`]) is the T5.1 bridge boundary:
//! the service reads the current table snippet and commits the rebuilt
//! snippet back through it (`[T5.1-ALIGN]`, spec §13 A1/A2).

#![forbid(unsafe_code)]

use crate::table_edit::{CellPos, DEFAULT_COL_WIDTH, NavDir, TableEditError, TableGrid};

/// Read-only view of the table anchor the host exposes to the service.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableHostView {
    /// Persisted `<table>` snippet (`Table.text`).
    pub snippet: String,
    /// Node readonly bit, supplied by the bridge.
    pub readonly: bool,
    /// Heavy/light variant, carried by the core anchor variant.
    pub is_light: bool,
}

/// Mutation the service performed in one user action.
///
/// The T5.2 txn layer groups these into a single `Atomic` undo step; the
/// service itself does not record history (`[T5.2-ALIGN]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableChange {
    CellEdited,
    RowAdded,
    RowDeleted,
    RowMoved,
    ColumnAdded,
    ColumnDeleted,
    ColumnMoved,
    ColumnWidthChanged,
}

/// Bridge boundary: how the service reads and writes the host table anchor.
///
/// Implemented by the T5.1 bridge adapter once the document bridge lands
/// (`[T5.1-ALIGN]`). Until then the service can be driven directly from a
/// parsed snippet in tests.
pub trait TableHost {
    /// Read the current table anchor view; `None` when the active host has
    /// no table anchor.
    fn current_table(&self) -> Option<TableHostView>;

    /// Commit a rebuilt `<table>` snippet back to the host document.
    fn commit_table_snippet(&mut self, snippet: &str) -> Result<(), TableEditError>;
}

/// Editor-facing table service wrapping a parsed [`TableGrid`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableEditService {
    grid: TableGrid,
    readonly: bool,
    dirty: bool,
    last_change: Option<TableChange>,
}

impl TableEditService {
    /// Build the service from a persisted snippet and the host readonly bit.
    pub fn from_snippet(
        snippet: &str,
        readonly: bool,
        is_light: bool,
    ) -> Result<Self, TableEditError> {
        let mut grid = TableGrid::parse(snippet)?;
        grid.is_light = is_light;
        grid.col_default = DEFAULT_COL_WIDTH;
        Ok(Self {
            grid,
            readonly,
            dirty: false,
            last_change: None,
        })
    }

    /// Build an empty service for a freshly created table.
    pub fn empty(rows: usize, cols: usize, is_light: bool, readonly: bool) -> Self {
        Self {
            grid: TableGrid::empty(rows, cols, is_light, DEFAULT_COL_WIDTH),
            readonly,
            dirty: false,
            last_change: None,
        }
    }

    #[must_use]
    pub fn grid(&self) -> &TableGrid {
        &self.grid
    }

    #[must_use]
    pub fn is_readonly(&self) -> bool {
        self.readonly
    }

    /// Whether the grid has an uncommitted change since the last commit.
    #[must_use]
    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    /// The last mutation performed in this user action, if any.
    #[must_use]
    pub fn last_change(&self) -> Option<TableChange> {
        self.last_change
    }

    /// Serialize the current grid to the persisted `<table>` snippet.
    #[must_use]
    pub fn snippet(&self) -> String {
        self.grid.to_xml()
    }

    fn gate(&self) -> Result<(), TableEditError> {
        if self.readonly {
            Err(TableEditError::ReadOnly)
        } else {
            Ok(())
        }
    }

    fn mark(&mut self, change: TableChange) {
        self.dirty = true;
        self.last_change = Some(change);
    }

    /// Replace a cell's text. Returns `Ok(true)` on an actual change; an
    /// identical value produces no dirty flag (spec E16).
    pub fn edit_cell(
        &mut self,
        row: usize,
        col: usize,
        text: String,
    ) -> Result<bool, TableEditError> {
        self.gate()?;
        let changed = self.grid.set_cell(row, col, text)?;
        if changed {
            self.mark(TableChange::CellEdited);
        }
        Ok(changed)
    }

    pub fn add_row(
        &mut self,
        after_row: usize,
        cells: Option<Vec<String>>,
    ) -> Result<(), TableEditError> {
        self.gate()?;
        self.grid.row_add(after_row, cells)?;
        self.mark(TableChange::RowAdded);
        Ok(())
    }

    pub fn delete_row(&mut self, row: usize) -> Result<(), TableEditError> {
        self.gate()?;
        self.grid.row_delete(row)?;
        self.mark(TableChange::RowDeleted);
        Ok(())
    }

    pub fn move_row_up(&mut self, row: usize) -> Result<(), TableEditError> {
        self.gate()?;
        self.grid.row_move_up(row)?;
        self.mark(TableChange::RowMoved);
        Ok(())
    }

    pub fn add_column(
        &mut self,
        after_col: usize,
        cells: Option<Vec<String>>,
    ) -> Result<(), TableEditError> {
        self.gate()?;
        self.grid.column_add(after_col, cells)?;
        self.mark(TableChange::ColumnAdded);
        Ok(())
    }

    pub fn delete_column(&mut self, col: usize) -> Result<(), TableEditError> {
        self.gate()?;
        self.grid.column_delete(col)?;
        self.mark(TableChange::ColumnDeleted);
        Ok(())
    }

    pub fn move_column_left(&mut self, col: usize) -> Result<(), TableEditError> {
        self.gate()?;
        self.grid.column_move_left(col)?;
        self.mark(TableChange::ColumnMoved);
        Ok(())
    }

    pub fn move_column_right(&mut self, col: usize) -> Result<(), TableEditError> {
        self.gate()?;
        self.grid.column_move_right(col)?;
        self.mark(TableChange::ColumnMoved);
        Ok(())
    }

    pub fn set_col_width(&mut self, width: i32, col: Option<usize>) -> Result<(), TableEditError> {
        self.gate()?;
        self.grid.set_col_width(width, col);
        self.mark(TableChange::ColumnWidthChanged);
        Ok(())
    }

    /// Navigation delegates to the grid; navigation never mutates the grid.
    #[must_use]
    pub fn navigate(&self, from: CellPos, dir: NavDir) -> Option<CellPos> {
        self.grid.navigate(from, dir)
    }

    /// Commit the current snippet through the host bridge, clearing the dirty
    /// flag. The T5.2 txn layer wraps this call in one `Atomic` action
    /// (`[T5.2-ALIGN]`).
    pub fn commit(&mut self, host: &mut impl TableHost) -> Result<(), TableEditError> {
        let snippet = self.snippet();
        host.commit_table_snippet(&snippet)?;
        self.dirty = false;
        Ok(())
    }
}

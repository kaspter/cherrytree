//! T5.7 table editing: pure-grid parse/serialize/navigation/structure matrix,
//! spec `docs/rust/spec/table-edit.md` §12 E1–E20.
//!
//! Headless only: no GPUI window, no fixture files. The persisted snippet
//! follows the upstream storage convention: the header row is serialized
//! last; parse moves it back to position 0 (spec §10.2).

#![forbid(unsafe_code)]

use ct_editor::table_edit::{CellPos, NavDir, TableEditError, TableGrid};
use ct_editor::table_service::{TableEditService, TableHost, TableHostView};

/// Build a persisted snippet: data rows first, header row last (upstream
/// write convention, `ct_storage_xml.cc:860-866`).
fn snippet(data: &[&[&str]], header: &[&str], is_light: bool, widths: &str) -> String {
    let mut out = String::new();
    out.push_str("<table char_offset=\"0\" justification=\"left\" col_min=\"60\" col_max=\"60\"");
    out.push_str(&format!(" col_widths=\"{widths}\""));
    if is_light {
        out.push_str(" is_light=\"1\"");
    }
    out.push('>');
    for row in data {
        out.push_str("<row>");
        for cell in *row {
            out.push_str("<cell>");
            out.push_str(&escape(cell));
            out.push_str("</cell>");
        }
        out.push_str("</row>");
    }
    out.push_str("<row>");
    for cell in header {
        out.push_str("<cell>");
        out.push_str(&escape(cell));
        out.push_str("</cell>");
    }
    out.push_str("</row></table>");
    out
}

fn escape(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn parse_rows(grid: &TableGrid) -> Vec<Vec<String>> {
    grid.rows.iter().map(|r| r.to_vec()).collect()
}

// E1: light snippet parses with header in row 0, cells and widths intact.
#[test]
fn e1_parses_light_grid() {
    let xml = snippet(&[&["a", "b"]], &["h1", "h2"], true, "105,75");
    let grid = TableGrid::parse(&xml).expect("light grid parses");
    assert!(grid.is_light);
    assert_eq!(grid.num_rows(), 2);
    assert_eq!(grid.num_columns(), 2);
    assert_eq!(parse_rows(&grid), vec![vec!["h1", "h2"], vec!["a", "b"]]);
    assert_eq!(grid.col_widths, vec![105, 75]);
}

// E2: heavy snippet parses with the heavy variant flag off.
#[test]
fn e2_parses_heavy_grid() {
    let xml = snippet(&[&["3", "4"]], &["йцукен", "2"], false, "0,0");
    let grid = TableGrid::parse(&xml).expect("heavy grid parses");
    assert!(!grid.is_light);
    assert_eq!(parse_rows(&grid), vec![vec!["йцукен", "2"], vec!["3", "4"]]);
}

// E3: short rows are padded with empty cells, no error.
#[test]
fn e3_short_rows_padded_empty() {
    let xml = "<table col_widths=\"0,0,0\"><row><cell>x</cell></row>\
        <row><cell>y</cell><cell>z</cell></row>\
        <row><cell>h1</cell><cell>h2</cell><cell>h3</cell></row>";
    let grid = TableGrid::parse(xml).expect("padded grid parses");
    assert_eq!(grid.num_columns(), 3);
    assert_eq!(
        parse_rows(&grid),
        vec![
            vec!["h1", "h2", "h3"],
            vec!["x", "", ""],
            vec!["y", "z", ""],
        ]
    );
}

// E4: serialization emits the header row as the last <row>.
#[test]
fn e4_serializes_header_last() {
    let xml = snippet(&[&["a", "b"]], &["h1", "h2"], false, "0,0");
    let grid = TableGrid::parse(&xml).expect("parse");
    let out = grid.to_xml();
    let last_row = out.rfind("<row>").expect("row block");
    let last_chunk = &out[last_row..];
    assert!(last_chunk.contains("<cell>h1</cell><cell>h2</cell>"));
    assert!(!last_chunk.contains("<cell>a</cell>"));
}

// E5: parse → serialize → parse round-trip keeps header and data rows intact.
#[test]
fn e5_roundtrip_header_data_not_swapped() {
    let xml = snippet(&[&["a", "b"], &["c", "d"]], &["h1", "h2"], true, "105,0");
    let grid = TableGrid::parse(&xml).expect("parse");
    let again = TableGrid::parse(&grid.to_xml()).expect("reparse");
    assert_eq!(parse_rows(&grid), parse_rows(&again));
    assert_eq!(
        parse_rows(&again),
        vec![vec!["h1", "h2"], vec!["a", "b"], vec!["c", "d"],]
    );
    assert_eq!(again.col_widths, vec![105, 0]);
}

// E6: Tab moves row-major; the last cell reports out of range (row add first).
#[test]
fn e6_tab_next_row_major_and_boundary() {
    let xml = snippet(&[&["a", "b"], &["c", "d"]], &["h1", "h2"], false, "0,0");
    let grid = TableGrid::parse(&xml).expect("parse");
    let start = CellPos::new(0, 0);
    assert_eq!(grid.navigate(start, NavDir::Next), Some(CellPos::new(0, 1)));
    assert_eq!(
        grid.navigate(CellPos::new(0, 1), NavDir::Next),
        Some(CellPos::new(1, 0))
    );
    let last = CellPos::new(2, 1);
    assert_eq!(grid.navigate(last, NavDir::Next), None);
}

// E7: Shift+Tab moves backward; the first cell reports out of range.
#[test]
fn e7_shift_tab_prev_row_major() {
    let xml = snippet(&[&["a", "b"]], &["h1", "h2"], false, "0,0");
    let grid = TableGrid::parse(&xml).expect("parse");
    assert_eq!(
        grid.navigate(CellPos::new(1, 1), NavDir::Prev),
        Some(CellPos::new(1, 0))
    );
    assert_eq!(
        grid.navigate(CellPos::new(1, 0), NavDir::Prev),
        Some(CellPos::new(0, 1))
    );
    assert_eq!(grid.navigate(CellPos::new(0, 0), NavDir::Prev), None);
}

// E8: Ctrl+\ / Alt+Ctrl+\ move same-column up/down; boundaries stop.
#[test]
fn e8_same_column_navigation() {
    let xml = snippet(&[&["a", "b"], &["c", "d"]], &["h1", "h2"], false, "0,0");
    let grid = TableGrid::parse(&xml).expect("parse");
    assert_eq!(
        grid.navigate(CellPos::new(2, 0), NavDir::UpSameCol),
        Some(CellPos::new(1, 0))
    );
    assert_eq!(
        grid.navigate(CellPos::new(1, 0), NavDir::DownSameCol),
        Some(CellPos::new(2, 0))
    );
    assert_eq!(grid.navigate(CellPos::new(0, 0), NavDir::UpSameCol), None);
    assert_eq!(grid.navigate(CellPos::new(2, 1), NavDir::DownSameCol), None);
}

// E9: arrow-key cross-cell navigation works in heavy, stays inside the cell
// in light.
#[test]
fn e9_arrows_cross_cell_heavy_only() {
    let heavy = TableGrid::parse(&snippet(
        &[&["a", "b"], &["c", "d"]],
        &["h1", "h2"],
        false,
        "0,0",
    ))
    .expect("heavy");
    let light =
        TableGrid::parse(&snippet(&[&["a", "b"]], &["h1", "h2"], true, "0,0")).expect("light");

    assert_eq!(
        heavy.navigate(CellPos::new(0, 0), NavDir::Right),
        Some(CellPos::new(0, 1))
    );
    assert_eq!(
        heavy.navigate(CellPos::new(1, 0), NavDir::Down),
        Some(CellPos::new(2, 0))
    );
    assert_eq!(light.navigate(CellPos::new(0, 0), NavDir::Right), None);
    assert_eq!(light.navigate(CellPos::new(1, 0), NavDir::Down), None);
    assert_eq!(light.navigate(CellPos::new(1, 0), NavDir::Left), None);
}

// E10: add an empty row after a given row; column alignment kept.
#[test]
fn e10_row_add_empty() {
    let xml = snippet(&[&["a", "b"]], &["h1", "h2"], false, "0,0");
    let mut grid = TableGrid::parse(&xml).expect("parse");
    grid.row_add(1, None).expect("row added");
    assert_eq!(grid.num_rows(), 3);
    assert_eq!(grid.rows[2], vec!["", ""]);
    assert_eq!(grid.col_widths, vec![0, 0]);
}

// E11: deleting the only row is rejected; the grid is unchanged.
#[test]
fn e11_single_row_delete_rejected() {
    let xml = snippet(&[], &["h1", "h2"], false, "0,0");
    let mut grid = TableGrid::parse(&xml).expect("parse");
    let before = parse_rows(&grid);
    let err = grid.row_delete(0).expect_err("delete rejected");
    assert!(matches!(err, TableEditError::OutOfRange));
    assert_eq!(parse_rows(&grid), before);
}

// E12: deleting the header promotes the next row to header.
#[test]
fn e12_header_delete_promotes_next_row() {
    let xml = snippet(&[&["a", "b"], &["c", "d"]], &["h1", "h2"], false, "0,0");
    let mut grid = TableGrid::parse(&xml).expect("parse");
    grid.row_delete(0).expect("header deleted");
    assert_eq!(parse_rows(&grid), vec![vec!["a", "b"], vec!["c", "d"]]);
}

// Row/column append at the end does not panic (after_row == num_rows()).
#[test]
fn row_column_append_at_end() {
    let xml = snippet(&[&["a", "b"]], &["h1", "h2"], false, "0,0");
    let mut grid = TableGrid::parse(&xml).expect("parse");
    grid.row_add(grid.num_rows(), None).expect("append row");
    assert_eq!(grid.rows.len(), 3);
    assert_eq!(grid.rows[2], vec!["", ""]);
    grid.column_add(grid.num_columns(), None)
        .expect("append column");
    assert_eq!(grid.num_columns(), 3);
    assert_eq!(grid.col_widths, vec![0, 0, 0]);
}

// E13: column add/delete keeps col_widths aligned with the column count.
#[test]
fn e13_column_add_delete_widths() {
    let xml = snippet(&[&["a", "b"]], &["h1", "h2"], false, "105,75");
    let mut grid = TableGrid::parse(&xml).expect("parse");
    grid.column_add(1, None).expect("column added");
    assert_eq!(grid.num_columns(), 3);
    assert_eq!(grid.col_widths, vec![105, 75, 0]);
    assert_eq!(grid.rows[0], vec!["h1", "h2", ""]);
    grid.column_delete(0).expect("column deleted");
    assert_eq!(grid.num_columns(), 2);
    assert_eq!(grid.col_widths, vec![75, 0]);
}

// E14: column move swaps cells and widths together.
#[test]
fn e14_column_move_swap_cells_widths() {
    let xml = snippet(&[&["a", "b"]], &["h1", "h2"], false, "105,75");
    let mut grid = TableGrid::parse(&xml).expect("parse");
    grid.column_move_right(0).expect("move right");
    assert_eq!(grid.rows[0], vec!["h2", "h1"]);
    assert_eq!(grid.col_widths, vec![75, 105]);
    grid.column_move_left(1).expect("move back");
    assert_eq!(grid.rows[0], vec!["h1", "h2"]);
    assert_eq!(grid.col_widths, vec![105, 75]);
}

// E15: width 0 resolves to the default; an explicit width overrides it.
#[test]
fn e15_column_width_resolution() {
    let xml = snippet(&[&["a", "b"]], &["h1", "h2"], false, "0,120");
    let grid = TableGrid::parse(&xml).expect("parse");
    assert_eq!(grid.get_col_width(0), 60);
    assert_eq!(grid.get_col_width(1), 120);
}

// E16: identical cell value produces no change flag.
#[test]
fn e16_same_cell_value_no_change() {
    let xml = snippet(&[&["a", "b"]], &["h1", "h2"], false, "0,0");
    let mut svc = TableEditService::from_snippet(&xml, false, false).expect("service");
    assert!(!svc.edit_cell(1, 0, "a".to_owned()).expect("no error"));
    assert!(!svc.is_dirty());
    assert!(svc.edit_cell(1, 0, "x".to_owned()).expect("changed"));
    assert!(svc.is_dirty());
}

// E17: XML entities in cell text survive serialize → parse round-trip.
#[test]
fn e17_entity_escape_roundtrip() {
    let raw = "& < > \" ' é ž";
    let xml = snippet(&[&[raw]], &["h1"], false, "0");
    let grid = TableGrid::parse(&xml).expect("parse");
    assert_eq!(grid.rows[1][0], raw);
    let again = TableGrid::parse(&grid.to_xml()).expect("reparse");
    assert_eq!(again.rows[1][0], raw);
}

// E18: colspan/rowspan attributes are tolerated and dropped.
#[test]
fn e18_span_attributes_ignored() {
    let xml = "<table col_widths=\"0\"><row><cell colspan=\"2\" rowspan=\"1\">a</cell></row>\
        <row><cell>h</cell></row>";
    let grid = TableGrid::parse(xml).expect("tolerated");
    assert_eq!(grid.rows[0], vec!["h"]);
    assert_eq!(grid.rows[1], vec!["a"]);
}

// E19: malformed snippet returns an error state instead of panicking.
#[test]
fn e19_malformed_snippet_error_state() {
    assert!(TableGrid::parse("not a table").is_err());
    assert!(TableGrid::parse("<table><row><cell>oops").is_err());
    assert!(TableGrid::parse("<table></table>").is_err());
}

// E20: read-only service rejects mutations; navigation still works.
#[test]
fn e20_readonly_rejects_mutations() {
    let xml = snippet(&[&["a", "b"]], &["h1", "h2"], false, "0,0");
    let mut svc = TableEditService::from_snippet(&xml, true, false).expect("service");
    assert!(matches!(
        svc.edit_cell(1, 0, "x".to_owned()),
        Err(TableEditError::ReadOnly)
    ));
    assert!(matches!(
        svc.add_row(1, None),
        Err(TableEditError::ReadOnly)
    ));
    assert!(matches!(svc.delete_row(1), Err(TableEditError::ReadOnly)));
    assert!(matches!(
        svc.add_column(0, None),
        Err(TableEditError::ReadOnly)
    ));
    assert!(matches!(
        svc.delete_column(0),
        Err(TableEditError::ReadOnly)
    ));
    assert!(svc.navigate(CellPos::new(0, 0), NavDir::Next).is_some());
}

// Service commit round-trips the snippet through a fake host bridge.
struct FakeHost {
    committed: Option<String>,
    readonly: bool,
}

impl TableHost for FakeHost {
    fn current_table(&self) -> Option<TableHostView> {
        self.committed.as_ref().map(|s| TableHostView {
            snippet: s.clone(),
            readonly: self.readonly,
            is_light: false,
        })
    }
    fn commit_table_snippet(&mut self, snippet: &str) -> Result<(), TableEditError> {
        self.committed = Some(snippet.to_owned());
        Ok(())
    }
}

#[test]
fn service_commit_roundtrips_snippet_via_host() {
    let xml = snippet(&[&["a", "b"]], &["h1", "h2"], false, "0,0");
    let mut svc = TableEditService::from_snippet(&xml, false, false).expect("service");
    svc.edit_cell(1, 0, "x".to_owned()).expect("edit");
    let mut host = FakeHost {
        committed: None,
        readonly: false,
    };
    svc.commit(&mut host).expect("commit");
    let committed = host.committed.expect("snippet committed");
    let rebuilt = TableGrid::parse(&committed).expect("reparse");
    assert_eq!(rebuilt.rows[1][0], "x");
    assert!(!svc.is_dirty());
}

// Heavy/light threshold matches the upstream rule (spec §2.1).
#[test]
fn light_threshold_rule() {
    assert!(!TableGrid::is_light_for(3, 3));
    assert!(TableGrid::is_light_for(5, 6));
    assert!(!TableGrid::is_light_for(5, 5));
}

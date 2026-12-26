//! Minimal `.ctb`/`.ctd` comparison harness for T1.2/T1.3.
//!
//! For `.ctb`, the loaded snapshot produced by `ct-storage` is normalized with
//! the canonical-dump rules and compared against an independent SQLite query
//! of the original six tables. For `.ctd`, `compare_ctd` builds independent
//! XML truth and compares it with the loaded model projection. T1.7 extends
//! this module to all storage kinds and the full fixture matrix.

use std::collections::BTreeMap;
use std::path::Path;

use ct_storage::ctb::{RawCell, RawTable, RawTables, load_ctb};
use rusqlite::{Connection, OpenFlags, types::ValueRef};
use serde::Serialize;
use serde_json::{Value, json};

use crate::{resolve_fixture, sha256_bytes};

/// One JSON Pointer difference between truth and loaded canonical dumps.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Difference {
    /// JSON Pointer into the canonical document payload.
    pub pointer: String,
    /// Value from the independent SQLite truth dump.
    pub truth: Value,
    /// Value from the `ct-storage` loaded dump.
    pub loaded: Value,
}

/// Result of comparing one fixture against its SQLite truth.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CompareReport {
    /// Fixture argument as supplied by the caller.
    pub fixture: String,
    /// Storage kind token (`ctb` for T1.2).
    pub storage_kind: String,
    /// Exact JSON equality flag.
    pub exact: bool,
    /// Number of JSON Pointer differences.
    pub difference_count: usize,
    /// Difference list (empty when `exact` is true).
    pub differences: Vec<Difference>,
}

/// Compare one `.ctb` fixture against an independent SQLite truth dump.
pub fn compare_fixture(fixture: &str, with_timestamps: bool) -> Result<CompareReport, String> {
    let path = resolve_fixture(fixture);
    if !path.is_file() {
        return Err(format!("fixture not found: {fixture}"));
    }
    let extension = path
        .extension()
        .and_then(|ext| ext.to_str())
        .map(str::to_ascii_lowercase);
    if extension.as_deref() == Some("ctd") {
        return crate::compare_ctd::compare_ctd_fixture(fixture, &path, with_timestamps);
    }
    if extension.as_deref() != Some("ctb") {
        return Err(format!(
            "compare supports .ctb and .ctd fixtures in T1.3: {fixture}"
        ));
    }

    let loaded = load_ctb(&path).map_err(|err| format!("cannot load {fixture}: {err}"))?;
    let truth_tables = read_truth_tables(&path)
        .map_err(|err| format!("cannot read SQLite truth for {fixture}: {err}"))?;
    let loaded_doc = canonical_document(&loaded.raw, with_timestamps)?;
    let truth_doc = canonical_document(&truth_tables, with_timestamps)?;

    let mut differences = Vec::new();
    diff_values("", &truth_doc, &loaded_doc, &mut differences);
    let exact = differences.is_empty();
    Ok(CompareReport {
        fixture: fixture.to_owned(),
        storage_kind: "ctb".to_owned(),
        exact,
        difference_count: differences.len(),
        differences,
    })
}

fn read_truth_tables(path: &Path) -> Result<RawTables, String> {
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|err| err.to_string())?;
    Ok(RawTables {
        node: query_truth_table(&conn, "node", "node_id ASC")?,
        codebox: query_truth_table(&conn, "codebox", "node_id ASC, offset ASC")?,
        grid: query_truth_table(&conn, "grid", "node_id ASC, offset ASC")?,
        image: query_truth_table(&conn, "image", "node_id ASC, offset ASC")?,
        children: query_truth_table(
            &conn,
            "children",
            "father_id ASC, sequence ASC, node_id ASC",
        )?,
        bookmark: query_truth_table(&conn, "bookmark", "node_id ASC, sequence ASC")?,
    })
}

fn query_truth_table(
    conn: &Connection,
    table: &'static str,
    order_by: &str,
) -> Result<RawTable, String> {
    let mut pragma = conn
        .prepare(&format!("PRAGMA table_info({table})"))
        .map_err(|err| err.to_string())?;
    let columns = pragma
        .query_map([], |row| row.get::<_, String>(1))
        .map_err(|err| err.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|err| err.to_string())?;
    if columns.is_empty() {
        return Err(format!("missing table '{table}'"));
    }
    let mut stmt = conn
        .prepare(&format!("SELECT * FROM {table} ORDER BY {order_by}"))
        .map_err(|err| err.to_string())?;
    let column_count = stmt.column_count();
    let rows = stmt
        .query_map([], |row| {
            let mut cells = Vec::with_capacity(column_count);
            for index in 0..column_count {
                cells.push(match row.get_ref(index)? {
                    ValueRef::Null => RawCell::Null,
                    ValueRef::Integer(value) => RawCell::Integer(value),
                    ValueRef::Real(value) => RawCell::Real(value),
                    ValueRef::Text(bytes) => match std::str::from_utf8(bytes) {
                        Ok(text) => RawCell::Text(text.to_owned()),
                        Err(_) => RawCell::InvalidText(bytes.to_owned()),
                    },
                    ValueRef::Blob(bytes) => RawCell::Blob(bytes.to_owned()),
                });
            }
            Ok(cells)
        })
        .map_err(|err| err.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|err| err.to_string())?;
    Ok(RawTable {
        name: table,
        columns,
        rows,
    })
}

fn canonical_document(tables: &RawTables, with_timestamps: bool) -> Result<Value, String> {
    let mut nodes = tables
        .node
        .rows
        .iter()
        .map(|row| node_json(&tables.node, row, with_timestamps))
        .collect::<Vec<_>>();
    nodes.sort_by_key(|value| value.get("node_id").and_then(Value::as_i64).unwrap_or(0));

    let mut codeboxes = tables
        .codebox
        .rows
        .iter()
        .map(|row| anchored_json(codebox_json(&tables.codebox, row)))
        .collect::<Vec<_>>();
    sort_anchored(&mut codeboxes);

    let mut grids = tables
        .grid
        .rows
        .iter()
        .map(|row| anchored_json(grid_json(&tables.grid, row)))
        .collect::<Vec<_>>();
    sort_anchored(&mut grids);

    let mut images = tables
        .image
        .rows
        .iter()
        .map(|row| anchored_json(image_json(&tables.image, row, with_timestamps)))
        .collect::<Vec<_>>();
    sort_anchored(&mut images);

    let mut children = tables
        .children
        .rows
        .iter()
        .map(|row| {
            let node_id = cell_int(&tables.children, row, "node_id");
            let father_id = cell_int(&tables.children, row, "father_id");
            let sequence = cell_int(&tables.children, row, "sequence");
            let master_id = if tables.children.column_index("master_id").is_none() {
                json!(0)
            } else {
                cell_preserve(&tables.children, row, "master_id")
            };
            (
                father_id,
                sequence,
                node_id,
                json!({
                    "node_id": node_id,
                    "father_id": father_id,
                    "sequence": sequence,
                    "master_id": master_id,
                }),
            )
        })
        .collect::<Vec<_>>();
    children.sort_by_key(|(father, sequence, node, _)| (*father, *sequence, *node));

    let mut bookmarks = tables
        .bookmark
        .rows
        .iter()
        .map(|row| {
            let node_id = cell_int(&tables.bookmark, row, "node_id");
            let sequence = cell_int(&tables.bookmark, row, "sequence");
            (
                node_id,
                sequence,
                json!({"node_id": node_id, "sequence": sequence}),
            )
        })
        .collect::<Vec<_>>();
    bookmarks.sort_by_key(|(node_id, sequence, _)| (*node_id, *sequence));

    Ok(json!({
        "storage_kind": "ctb",
        "nodes": nodes,
        "codeboxes": codeboxes.into_iter().map(|(_, _, value)| value).collect::<Vec<_>>(),
        "grids": grids.into_iter().map(|(_, _, value)| value).collect::<Vec<_>>(),
        "images": images.into_iter().map(|(_, _, value)| value).collect::<Vec<_>>(),
        "children": children.into_iter().map(|(_, _, _, value)| value).collect::<Vec<_>>(),
        "bookmarks": bookmarks.into_iter().map(|(_, _, value)| value).collect::<Vec<_>>(),
    }))
}

fn anchored_json(value: Value) -> (i64, i64, Value) {
    let node_id = value.get("node_id").and_then(Value::as_i64).unwrap_or(0);
    let offset = value.get("offset").and_then(Value::as_i64).unwrap_or(0);
    (node_id, offset, value)
}

fn sort_anchored(entries: &mut [(i64, i64, Value)]) {
    entries.sort_by(|left, right| {
        (
            left.0,
            left.1,
            serde_json::to_string(&left.2).unwrap_or_default(),
        )
            .cmp(&(
                right.0,
                right.1,
                serde_json::to_string(&right.2).unwrap_or_default(),
            ))
    });
}

fn node_json(table: &RawTable, row: &[RawCell], with_timestamps: bool) -> Value {
    let node_id = cell_int(table, row, "node_id");
    let is_ro = cell_int(table, row, "is_ro");
    let is_richtxt = cell_int(table, row, "is_richtxt");
    let level = cell_int(table, row, "level");
    json!({
        "node_id": node_id,
        "name": cell_text(table, row, "name"),
        "txt": cell_text(table, row, "txt"),
        "syntax": cell_text(table, row, "syntax"),
        "tags": cell_text(table, row, "tags"),
        "is_ro": {
            "raw": is_ro,
            "custom_icon_id": is_ro >> 1,
            "is_readonly": (is_ro & 1) != 0,
        },
        "is_richtxt": {
            "raw": is_richtxt,
            "is_bold": ((is_richtxt >> 1) & 1) != 0,
            "is_italic": ((is_richtxt >> 27) & 1) != 0,
            "is_underline": ((is_richtxt >> 28) & 1) != 0,
            "is_strike": ((is_richtxt >> 29) & 1) != 0,
            "foreground_set": ((is_richtxt >> 2) & 1) != 0,
            "foreground_rgb24": (is_richtxt >> 3) & 0x00FF_FFFF,
            "is_rich": (is_richtxt & 1) != 0,
        },
        "has_codebox": cell_int(table, row, "has_codebox") != 0,
        "has_table": cell_int(table, row, "has_table") != 0,
        "has_image": cell_int(table, row, "has_image") != 0,
        "level": {
            "raw": level,
            "exclude_child_from_search": ((level >> 1) & 1) != 0,
            "exclude_me_from_search": (level & 1) != 0,
        },
        "ts_creation": timestamp_value(table, row, "ts_creation", with_timestamps),
        "ts_lastsave": timestamp_value(table, row, "ts_lastsave", with_timestamps),
    })
}

fn codebox_json(table: &RawTable, row: &[RawCell]) -> Value {
    json!({
        "node_id": cell_int(table, row, "node_id"),
        "offset": cell_int(table, row, "offset"),
        "justification": cell_text(table, row, "justification"),
        "txt": cell_text(table, row, "txt"),
        "syntax": cell_text(table, row, "syntax"),
        "width": cell_int(table, row, "width"),
        "height": cell_int(table, row, "height"),
        "is_width_pix": cell_int(table, row, "is_width_pix") != 0,
        "do_highl_bra": cell_int(table, row, "do_highl_bra") != 0,
        "do_show_linenum": cell_int(table, row, "do_show_linenum") != 0,
    })
}

fn grid_json(table: &RawTable, row: &[RawCell]) -> Value {
    json!({
        "node_id": cell_int(table, row, "node_id"),
        "offset": cell_int(table, row, "offset"),
        "justification": cell_text(table, row, "justification"),
        "txt": cell_text(table, row, "txt"),
        "col_min": cell_int(table, row, "col_min"),
        "col_max": cell_int(table, row, "col_max"),
    })
}

fn image_json(table: &RawTable, row: &[RawCell], with_timestamps: bool) -> Value {
    let blob = cell_bytes(table, row, "png");
    let (png_sha256, png_byte_len) = if blob.is_empty() {
        (String::new(), 0)
    } else {
        (sha256_bytes(&blob), blob.len())
    };
    json!({
        "node_id": cell_int(table, row, "node_id"),
        "offset": cell_int(table, row, "offset"),
        "justification": cell_text(table, row, "justification"),
        "anchor": cell_text(table, row, "anchor"),
        "png_sha256": png_sha256,
        "png_byte_len": png_byte_len,
        "filename": text_field_or_default(table, row, "filename", ""),
        "link": text_field_or_default(table, row, "link", ""),
        "time": timestamp_value(table, row, "time", with_timestamps),
    })
}

fn raw_cell_text(cell: Option<&RawCell>) -> Value {
    match cell {
        None | Some(RawCell::Null) => Value::Null,
        Some(RawCell::Text(text)) => Value::String(text.clone()),
        Some(RawCell::InvalidText(bytes)) | Some(RawCell::Blob(bytes)) => {
            let mut hex = String::with_capacity(bytes.len() * 2);
            for byte in bytes {
                use std::fmt::Write as _;
                let _ = write!(hex, "{byte:02x}");
            }
            json!({"hex": hex})
        }
        Some(RawCell::Integer(value)) => Value::String(value.to_string()),
        Some(RawCell::Real(value)) => Value::String(value.to_string()),
    }
}

fn cell_text(table: &RawTable, row: &[RawCell], column: &str) -> Value {
    raw_cell_text(table.cell(row, column))
}

fn text_field_or_default(table: &RawTable, row: &[RawCell], column: &str, default: &str) -> Value {
    if table.column_index(column).is_none() {
        Value::String(default.to_owned())
    } else {
        cell_text(table, row, column)
    }
}

fn cell_int(table: &RawTable, row: &[RawCell], column: &str) -> i64 {
    match table.cell(row, column) {
        None | Some(RawCell::Null) => 0,
        Some(RawCell::Integer(value)) => *value,
        Some(RawCell::Real(value)) => *value as i64,
        Some(RawCell::Text(text)) => text.trim().parse::<i64>().unwrap_or(0),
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

fn cell_preserve(table: &RawTable, row: &[RawCell], column: &str) -> Value {
    match table.cell(row, column) {
        None | Some(RawCell::Null) => Value::Null,
        Some(RawCell::Integer(value)) => json!(value),
        Some(RawCell::Real(value)) => {
            serde_json::Number::from_f64(*value).map_or(Value::Null, Value::Number)
        }
        Some(RawCell::Text(text)) => Value::String(text.clone()),
        Some(RawCell::InvalidText(bytes)) | Some(RawCell::Blob(bytes)) => {
            let hex = bytes.iter().map(|b| format!("{b:02x}")).collect::<String>();
            json!({"hex": hex})
        }
    }
}

fn timestamp_value(
    table: &RawTable,
    row: &[RawCell],
    column: &str,
    with_timestamps: bool,
) -> Value {
    if !with_timestamps {
        return Value::String("<TS>".to_owned());
    }
    if table.column_index(column).is_none() {
        Value::from(0)
    } else {
        cell_preserve(table, row, column)
    }
}

fn escape_pointer_token(token: &str) -> String {
    token.replace('~', "~0").replace('/', "~1")
}

pub(crate) fn diff_values(path: &str, truth: &Value, loaded: &Value, out: &mut Vec<Difference>) {
    match (truth, loaded) {
        (Value::Object(truth_map), Value::Object(loaded_map)) => {
            let mut keys = BTreeMap::new();
            for key in truth_map.keys() {
                keys.insert(key.as_str(), ());
            }
            for key in loaded_map.keys() {
                keys.insert(key.as_str(), ());
            }
            for key in keys.keys() {
                let pointer = format!("{path}/{}", escape_pointer_token(key));
                match (truth_map.get(*key), loaded_map.get(*key)) {
                    (Some(truth_value), Some(loaded_value)) => {
                        diff_values(&pointer, truth_value, loaded_value, out);
                    }
                    (Some(truth_value), None) => out.push(Difference {
                        pointer,
                        truth: truth_value.clone(),
                        loaded: Value::Null,
                    }),
                    (None, Some(loaded_value)) => out.push(Difference {
                        pointer,
                        truth: Value::Null,
                        loaded: loaded_value.clone(),
                    }),
                    (None, None) => {}
                }
            }
        }
        (Value::Array(truth_items), Value::Array(loaded_items)) => {
            if truth_items.len() != loaded_items.len() {
                out.push(Difference {
                    pointer: path.to_owned(),
                    truth: json!(truth_items.len()),
                    loaded: json!(loaded_items.len()),
                });
            }
            for (index, (truth_item, loaded_item)) in
                truth_items.iter().zip(loaded_items.iter()).enumerate()
            {
                diff_values(&format!("{path}/{index}"), truth_item, loaded_item, out);
            }
        }
        _ if truth != loaded => out.push(Difference {
            pointer: path.to_owned(),
            truth: truth.clone(),
            loaded: loaded.clone(),
        }),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::{Difference, compare_fixture, diff_values};

    #[test]
    fn compare_ctb_fixtures_zero_diff() {
        for fixture in ["test_документ.ctb", "mimetype_ctb.ctb"] {
            let report = compare_fixture(fixture, false).expect("compare succeeds");
            assert!(report.exact, "{fixture} must match SQLite truth");
            assert_eq!(report.difference_count, 0, "{fixture}");
            assert!(report.differences.is_empty(), "{fixture}");
        }
    }

    #[test]
    fn diff_values_reports_json_pointer() {
        let truth = serde_json::json!({"nodes": [{"name": "a"}]});
        let loaded = serde_json::json!({"nodes": [{"name": "b"}]});
        let mut diffs = Vec::<Difference>::new();
        diff_values("", &truth, &loaded, &mut diffs);
        assert_eq!(diffs.len(), 1);
        assert_eq!(diffs[0].pointer, "/nodes/0/name");
        assert_eq!(diffs[0].truth, serde_json::json!("a"));
        assert_eq!(diffs[0].loaded, serde_json::json!("b"));
    }
}

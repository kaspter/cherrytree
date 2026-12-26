//! `.ctb` 比对：加载侧 `load_ctb`，真值侧独立只读 SQLite 查询。
//!
//! 两侧都把六张原始表投影为统一 canonical JSON；富文本节点（`syntax ==
//! "custom-colors"`）的 `node.txt` placeholder 经 `ct_format::parse_node_markup`
//! 解析为 blocks/spans，纯文本节点用单个 unstyled span。锚点 offset 按
//! `ctd-schema.md` §4.4.1 扣除此前锚定对象占位后归一化。

use std::path::Path;

use ct_core::{Justification, NodeContent, RICH_TEXT_SYNTAX};
use ct_format::parse_node_markup;
use ct_storage::ctb::{RawCell, RawTable, RawTables, load_ctb};
use rusqlite::{Connection, OpenFlags, types::ValueRef};
use serde_json::{Value, json};

use crate::compare::CompareReport;
use crate::unify::blocks_slice_json;

/// 比对单个 `.ctb` fixture。
pub(crate) fn compare_ctb_fixture(
    fixture: &str,
    path: &Path,
    with_timestamps: bool,
) -> Result<CompareReport, String> {
    let loaded = load_ctb(path).map_err(|err| format!("cannot load {fixture}: {err}"))?;
    let truth_tables = read_truth_tables(path)
        .map_err(|err| format!("cannot read SQLite truth for {fixture}: {err}"))?;
    let truth_doc = project_ctb_raw(&truth_tables, "ctb", with_timestamps)?;
    let loaded_doc = project_ctb_raw(&loaded.raw, "ctb", with_timestamps)?;
    diff_and_report(fixture, "ctb", &truth_doc, &loaded_doc)
}

// ---------------------------------------------------------------------------
// 真值侧：独立 SQLite 查询。
// ---------------------------------------------------------------------------

pub(crate) fn read_truth_tables(path: &Path) -> Result<RawTables, String> {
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

// ---------------------------------------------------------------------------
// 两侧共享的原始表投影。
// ---------------------------------------------------------------------------

pub(crate) fn project_ctb_raw(
    tables: &RawTables,
    storage_kind: &str,
    with_timestamps: bool,
) -> Result<Value, String> {
    let mut nodes = tables
        .node
        .rows
        .iter()
        .map(|row| node_json(&tables.node, row, with_timestamps))
        .collect::<Result<Vec<_>, _>>()?;
    nodes.sort_by_key(|value| value.get("node_id").and_then(Value::as_i64).unwrap_or(0));

    let mut codeboxes = anchor_entries(tables.codebox.rows.iter().map(|row| {
        let node_id = cell_int(&tables.codebox, row, "node_id");
        let raw_offset = cell_int(&tables.codebox, row, "offset");
        (node_id, raw_offset, 0, codebox_json(&tables.codebox, row))
    }));
    sort_anchored(&mut codeboxes);

    let mut grids = anchor_entries(tables.grid.rows.iter().map(|row| {
        let node_id = cell_int(&tables.grid, row, "node_id");
        let raw_offset = cell_int(&tables.grid, row, "offset");
        (node_id, raw_offset, 1, grid_json(&tables.grid, row))
    }));
    sort_anchored(&mut grids);

    let mut images = anchor_entries(tables.image.rows.iter().map(|row| {
        let node_id = cell_int(&tables.image, row, "node_id");
        let raw_offset = cell_int(&tables.image, row, "offset");
        (
            node_id,
            raw_offset,
            2,
            image_json(&tables.image, row, with_timestamps),
        )
    }));
    sort_anchored(&mut images);

    let mut children = tables
        .children
        .rows
        .iter()
        .map(|row| {
            let node_id = cell_int(&tables.children, row, "node_id");
            let father_id = cell_int(&tables.children, row, "father_id");
            let sequence = cell_int(&tables.children, row, "sequence");
            let master_id = truth_master_id(&tables.children, row);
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
        "storage_kind": storage_kind,
        "nodes": nodes,
        "codeboxes": codeboxes.into_iter().map(|(_, _, value)| value).collect::<Vec<_>>(),
        "grids": grids.into_iter().map(|(_, _, value)| value).collect::<Vec<_>>(),
        "images": images.into_iter().map(|(_, _, value)| value).collect::<Vec<_>>(),
        "children": children.into_iter().map(|(_, _, _, value)| value).collect::<Vec<_>>(),
        "bookmarks": bookmarks.into_iter().map(|(_, _, value)| value).collect::<Vec<_>>(),
    }))
}

/// 按节点汇总锚点行，扣除此前锚定对象占位后输出归一化 offset。
///
/// 顺序按文档顺序（offset 升序，并列时按表优先级 codebox/grid/image）；第 i 个
/// 锚点的归一化 offset = raw.saturating_sub(i)（§4.4.1）。
fn anchor_entries(rows: impl Iterator<Item = (i64, i64, u8, Value)>) -> Vec<(i64, i64, Value)> {
    let mut by_node: std::collections::BTreeMap<i64, Vec<(i64, u8, Value)>> =
        std::collections::BTreeMap::new();
    for (node_id, raw_offset, priority, value) in rows {
        by_node
            .entry(node_id)
            .or_default()
            .push((raw_offset, priority, value));
    }
    let mut out = Vec::new();
    for (node_id, mut entries) in by_node {
        entries.sort_by_key(|(raw_offset, priority, _)| (*raw_offset, *priority));
        for (prior, (raw_offset, _, mut value)) in entries.into_iter().enumerate() {
            let normalized = raw_offset.saturating_sub(i64::try_from(prior).unwrap_or(i64::MAX));
            if let Some(offset) = value.get_mut("offset") {
                *offset = json!(normalized);
            }
            out.push((node_id, normalized, value));
        }
    }
    out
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

fn node_json(table: &RawTable, row: &[RawCell], with_timestamps: bool) -> Result<Value, String> {
    let node_id = cell_int(table, row, "node_id");
    let is_ro = cell_int(table, row, "is_ro");
    let is_richtxt = cell_int(table, row, "is_richtxt");
    let level = cell_int(table, row, "level");
    let txt_raw = cell_str(table, row, "txt");
    let syntax = cell_str(table, row, "syntax");
    let blocks = blocks_for_node(&syntax, &txt_raw)?;
    let plain_text = plain_text_of_blocks(&blocks);
    Ok(json!({
        "node_id": node_id,
        "name": cell_text(table, row, "name"),
        "txt": plain_text,
        "syntax": syntax,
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
        "blocks": blocks_slice_json(&blocks),
    }))
}

/// 富文本节点解析 placeholder markup；纯文本节点退化为单个 unstyled span。
fn blocks_for_node(syntax: &str, txt: &str) -> Result<Vec<ct_core::Block>, String> {
    if syntax == RICH_TEXT_SYNTAX {
        let content = parse_node_markup(txt).map_err(|err| err.to_string())?;
        Ok(content.blocks)
    } else {
        Ok(NodeContent::from_plain_text(txt).blocks)
    }
}

fn plain_text_of_blocks(blocks: &[ct_core::Block]) -> String {
    let mut out = String::new();
    for block in blocks {
        for span in &block.spans {
            out.push_str(&span.text);
        }
    }
    out
}

fn codebox_json(table: &RawTable, row: &[RawCell]) -> Value {
    json!({
        "node_id": cell_int(table, row, "node_id"),
        "offset": cell_int(table, row, "offset"),
        "justification": truth_justification(table, row),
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
    let txt = cell_text(table, row, "txt")
        .as_str()
        .unwrap_or_default()
        .to_owned();
    json!({
        "node_id": cell_int(table, row, "node_id"),
        "offset": cell_int(table, row, "offset"),
        "justification": truth_justification(table, row),
        "txt": txt,
        "col_min": cell_int(table, row, "col_min"),
        "col_max": cell_int(table, row, "col_max"),
        "is_light": table_is_light(&txt),
    })
}

const LATEX_SPECIAL_FILENAME: &str = "__ct_special.tex";

fn image_json(table: &RawTable, row: &[RawCell], with_timestamps: bool) -> Value {
    let blob = cell_bytes(table, row, "png");
    let (blob_sha256, blob_len) = if blob.is_empty() {
        (String::new(), 0)
    } else {
        (crate::sha256_bytes(&blob), blob.len())
    };
    let anchor = cell_str(table, row, "anchor");
    let filename = text_field_or_default(table, row, "filename", "");
    let filename = filename.as_str().unwrap_or_default().to_owned();
    let (kind, state, link) = if !anchor.is_empty() {
        (
            "anchor",
            crate::unify::anchor_state(&anchor, false),
            String::new(),
        )
    } else if filename == LATEX_SPECIAL_FILENAME {
        ("latex", "none", String::new())
    } else if !filename.is_empty() {
        ("embfile", "none", String::new())
    } else {
        ("png", "none", cell_str(table, row, "link"))
    };
    json!({
        "node_id": cell_int(table, row, "node_id"),
        "offset": cell_int(table, row, "offset"),
        "justification": truth_justification(table, row),
        "kind": kind,
        "anchor": anchor,
        "state": state,
        "filename": filename,
        "link": link,
        "blob_sha256": blob_sha256,
        "blob_len": blob_len,
        "time": timestamp_value(table, row, "time", with_timestamps),
    })
}

/// 真值侧 justification 归一化：空串、缺省、未知 token 统一归 `"left"`（H-03，
/// 对齐读侧 `decode_justification` 与 `Justification::Left` 缺省口径）。
fn truth_justification(table: &RawTable, row: &[RawCell]) -> Value {
    let raw = match table.cell(row, "justification") {
        Some(RawCell::Text(text)) => text.clone(),
        _ => String::new(),
    };
    Value::String(
        Justification::parse(&raw)
            .unwrap_or(Justification::Left)
            .as_str()
            .to_owned(),
    )
}

/// 从 `grid.txt` 原始片段识别轻量表（`is_light="1"` / `"true"`，单双引号兼容，
/// 大小写不敏感；其他值或缺省归 `false`，H-03）。
fn table_is_light(xml: &str) -> bool {
    let Some(after_tag) = xml.find("<table") else {
        return false;
    };
    let after_tag = after_tag + "<table".len();
    let Some(attr) = xml[after_tag..].find("is_light=") else {
        return false;
    };
    let eq = after_tag + attr + "is_light=".len();
    let rest = xml[eq..].trim_start();
    let Some(quote) = rest.chars().next() else {
        return false;
    };
    if quote != '"' && quote != '\'' {
        return false;
    }
    let value = rest.trim_start_matches(quote);
    let Some(end) = value.find(quote) else {
        return false;
    };
    let parsed = value[..end].trim();
    parsed == "1" || parsed.eq_ignore_ascii_case("true")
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

fn cell_str(table: &RawTable, row: &[RawCell], column: &str) -> String {
    match table.cell(row, column) {
        Some(RawCell::Text(text)) => text.clone(),
        _ => String::new(),
    }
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

/// `master_id` 为 legacy 可选列：缺列按旧 3 列 schema 归一化为 0；列存在时
/// NULL 保留 JSON `null`，`0`→`0`，`>0`→整数原值（canonical §2.7/§4.5）。
fn truth_master_id(table: &RawTable, row: &[RawCell]) -> Value {
    if table.column_index("master_id").is_none() {
        return json!(0);
    }
    match table.cell(row, "master_id") {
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

fn diff_and_report(
    fixture: &str,
    storage_kind: &str,
    truth: &Value,
    loaded: &Value,
) -> Result<CompareReport, String> {
    let mut differences = Vec::new();
    crate::compare::diff_values("", truth, loaded, &mut differences);
    let exact = differences.is_empty();
    Ok(CompareReport {
        fixture: fixture.to_owned(),
        storage_kind: storage_kind.to_owned(),
        exact,
        difference_count: differences.len(),
        differences,
        error: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn children_master_id_null_is_preserved() {
        let path = crate::resolve_fixture("test_документ.ctb");
        let tables = read_truth_tables(&path).expect("truth tables");
        let doc = project_ctb_raw(&tables, "ctb", false).expect("project");
        let children = doc["children"].as_array().expect("children");
        let by_node: HashMap<i64, &Value> = children
            .iter()
            .map(|child| (child["node_id"].as_i64().unwrap(), child))
            .collect();
        // §2.7/§4.5：SQLite NULL 保留 JSON `null`，与 `0` 不等价。
        for node in [1, 2, 4, 3, 6, 7, 8, 9] {
            assert_eq!(
                by_node[&node]["master_id"],
                Value::Null,
                "node {node} master_id must be null"
            );
        }
        assert_eq!(by_node[&5]["master_id"], json!(0));
        assert_eq!(by_node[&10]["master_id"], json!(5));

        let legacy = project_ctb_raw(
            &read_truth_tables(&crate::resolve_fixture("mimetype_ctb.ctb")).expect("truth"),
            "ctb",
            false,
        )
        .expect("project");
        for child in legacy["children"].as_array().expect("children") {
            assert_eq!(child["master_id"], json!(0));
        }
    }

    #[test]
    fn ctb_truth_field_tamper_is_detected() {
        let path = crate::resolve_fixture("test_документ.ctb");
        let loaded = load_ctb(&path).expect("fixture loads");
        let truth_tables = read_truth_tables(&path).expect("truth tables");
        let mut truth_doc = project_ctb_raw(&truth_tables, "ctb", false).expect("truth");
        let loaded_doc = project_ctb_raw(&loaded.raw, "ctb", false).expect("loaded");
        truth_doc["nodes"][0]["name"] = json!("TAMPERED");
        let mut differences = Vec::new();
        crate::compare::diff_values("", &truth_doc, &loaded_doc, &mut differences);
        assert!(!differences.is_empty());
        assert!(
            differences
                .iter()
                .any(|diff| diff.pointer.ends_with("/name")),
            "expected a name difference, got {differences:?}"
        );
    }

    #[test]
    fn table_is_light_recognizes_both_quotes() {
        assert!(table_is_light(
            "<table col_widths=\"105,75\" is_light=\"1\">"
        ));
        assert!(table_is_light("<table is_light='1'>"));
        assert!(table_is_light("<table is_light=\"true\">"));
        assert!(table_is_light("<table is_light='True'>"));
        assert!(!table_is_light("<table>"));
        assert!(!table_is_light("<table is_light=\"0\">"));
        assert!(!table_is_light("<table is_light=\"false\">"));
    }

    #[test]
    fn truth_justification_defaults_unknown_to_left() {
        let cases: [(&str, &str); 5] = [
            ("", "left"),
            ("center", "center"),
            ("right", "right"),
            ("fill", "fill"),
            ("justify", "left"),
        ];
        for (raw, expected) in cases {
            let table = RawTable {
                name: "grid",
                columns: vec!["justification".to_owned()],
                rows: Vec::new(),
            };
            let row = vec![RawCell::Text(raw.to_owned())];
            let value = truth_justification(&table, &row);
            assert_eq!(value, Value::String(expected.to_owned()), "raw={raw}");
        }
        // Missing column / NULL cell falls back to the default left.
        let table = RawTable {
            name: "grid",
            columns: Vec::new(),
            rows: Vec::new(),
        };
        let value = truth_justification(&table, &[]);
        assert_eq!(value, Value::String("left".to_owned()));
    }
}

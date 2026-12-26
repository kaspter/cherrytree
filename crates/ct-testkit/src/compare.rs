//! 全格式 exact diff harness：fixture 分派、差异记录与全量汇总。
//!
//! 加载侧只调用 `ct-storage` 读取器；真值侧由各格式模块用独立 SQLite 查询 /
//! XML 解析 / 目录 walker 构建。两侧都投影为统一 canonical JSON 后按 JSON
//! Pointer 逐值比较。

use std::collections::BTreeMap;

use serde::Serialize;
use serde_json::{Value, json};

use crate::unify::{FixtureEntry, FixtureKind, SummaryReport};

/// 一个 JSON Pointer 差异：真值侧与加载侧的对应值。
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Difference {
    /// JSON Pointer 指向 canonical document 中的字段。
    pub pointer: String,
    /// 独立真值侧的值。
    pub truth: Value,
    /// `ct-storage` 加载侧的值。
    pub loaded: Value,
}

/// 单个 fixture 的比对结果。
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CompareReport {
    /// 调用方传入的 fixture 名称 / 路径。
    pub fixture: String,
    /// 存储格式 token（`ctb|ctd|ctx|ctz|multifile`）。
    pub storage_kind: String,
    /// 是否 exact。
    pub exact: bool,
    /// 差异数量。
    pub difference_count: usize,
    /// 差异明细（exact 时为空）。
    pub differences: Vec<Difference>,
    /// 可选加载 / 解析错误消息（不含口令与整段原文）。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// 比较单个 fixture（名称或路径，文件 / 目录均可解析）。
pub fn compare_fixture(fixture: &str, with_timestamps: bool) -> Result<CompareReport, String> {
    let report = compare_fixture_report(fixture, with_timestamps);
    match report.error {
        Some(err) => Err(err),
        None => Ok(report),
    }
}

/// 比较单个 fixture；任何装配 / 加载错误都进入报告的 `error` 字段（H-01），
/// 不再只向 stderr 吐裸串。
pub fn compare_fixture_report(fixture: &str, with_timestamps: bool) -> CompareReport {
    let path = crate::resolve_fixture(fixture);
    let kind = if path.is_dir() {
        FixtureKind::Multifile
    } else {
        match FixtureKind::from_path(&path) {
            Some(kind) => kind,
            None => {
                return CompareReport {
                    fixture: fixture.to_owned(),
                    storage_kind: "unknown".to_owned(),
                    exact: false,
                    difference_count: 0,
                    differences: Vec::new(),
                    error: Some(format!("unsupported fixture format: {fixture}")),
                };
            }
        }
    };
    let entry = FixtureEntry {
        rel: fixture.to_owned(),
        path,
        kind,
    };
    match compare_entry(&entry, with_timestamps) {
        Ok(report) => report,
        Err(err) => CompareReport {
            fixture: fixture.to_owned(),
            storage_kind: kind.as_str().to_owned(),
            exact: false,
            difference_count: 0,
            differences: Vec::new(),
            error: Some(err),
        },
    }
}

/// 全量比对发现的全部 fixture；任一加载错误记为非 exact 报告。
pub fn compare_all(with_timestamps: bool) -> Result<SummaryReport, String> {
    let entries = crate::unify::discover_fixtures()
        .map_err(|err| format!("cannot discover fixtures: {err}"))?;
    let mut fixtures = Vec::with_capacity(entries.len());
    let mut difference_count = 0usize;
    let mut exact = true;
    for entry in &entries {
        match compare_entry(entry, with_timestamps) {
            Ok(report) => {
                exact &= report.exact;
                difference_count += report.difference_count;
                fixtures.push(report);
            }
            Err(err) => {
                exact = false;
                fixtures.push(CompareReport {
                    fixture: entry.rel.clone(),
                    storage_kind: entry.kind.as_str().to_owned(),
                    exact: false,
                    difference_count: 0,
                    differences: Vec::new(),
                    error: Some(err),
                });
            }
        }
    }
    Ok(SummaryReport {
        schema_version: crate::CANONICAL_DUMP_SCHEMA_VERSION,
        with_timestamps,
        fixture_count: fixtures.len(),
        exact,
        difference_count,
        fixtures,
    })
}

fn compare_entry(entry: &FixtureEntry, with_timestamps: bool) -> Result<CompareReport, String> {
    match entry.kind {
        FixtureKind::Ctb => {
            crate::compare_ctb::compare_ctb_fixture(&entry.rel, &entry.path, with_timestamps)
        }
        FixtureKind::Ctd => {
            crate::compare_ctd::compare_ctd_fixture(&entry.rel, &entry.path, with_timestamps)
        }
        FixtureKind::Ctx | FixtureKind::Ctz => {
            crate::compare_crypt::compare_crypt_fixture(&entry.rel, &entry.path, with_timestamps)
        }
        FixtureKind::Multifile => crate::compare_multi::compare_multifile_fixture(
            &entry.rel,
            &entry.path,
            with_timestamps,
        ),
    }
}

/// 逐 JSON Pointer 递归比较两份 canonical JSON。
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

fn escape_pointer_token(token: &str) -> String {
    token.replace('~', "~0").replace('/', "~1")
}

#[cfg(test)]
mod tests {
    use super::{Difference, compare_fixture, compare_fixture_report, diff_values};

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
    fn compare_missing_fixture_reports_structured_error() {
        let report = compare_fixture_report("does_not_exist.ctb", false);
        assert!(!report.exact);
        assert!(
            report.error.is_some(),
            "missing path must land in error field"
        );
        assert!(report.differences.is_empty());
    }

    #[test]
    fn compare_unsupported_extension_reports_structured_error() {
        let report = compare_fixture_report("bom_utf8.txt", false);
        assert_eq!(report.storage_kind, "unknown");
        assert!(
            report.error.is_some(),
            "unsupported extension must land in error field"
        );
    }

    #[test]
    fn compare_corrupt_fixture_reports_structured_error() {
        let dir = std::env::temp_dir().join("ct-t24-corrupt-ctd");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        let bad = dir.join("bad.ctd");
        std::fs::write(&bad, "<not well-formed xml").expect("write corrupt fixture");
        let report = compare_fixture_report(bad.to_str().unwrap(), false);
        assert!(!report.exact);
        assert!(
            report.error.is_some(),
            "load/parse failure must land in error field"
        );
        let _ = std::fs::remove_dir_all(&dir);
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

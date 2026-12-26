//! 目录型多文件存储比对：加载侧 `load_multifile`，真值侧独立目录 walker。
//!
//! 真值侧不调用 `ct-storage::multifile` 读取器：递归读 `subnodes.lst` /
//! `bookmarks.lst` / `<id>/node.xml`，按 `sha256sum` 在节点目录读外部 blob；
//! 共享节点只保留 `children` 行，不重复投影 master 的节点与锚点；畸形 XML 按
//! T1.6 冻结的 header-only 兜底语义构造（头部属性保留、`readonly="1"`、
//! 正文替换为单个 `PARSING ERROR` 纯文本块）。

use std::collections::HashSet;
use std::path::Path;

use ct_storage::multifile::load_multifile;
use serde_json::{Value, json};

use crate::compare::CompareReport;
use crate::compare_ctd::{
    TruthChild, TruthNode, parse_i64_opt, parse_truth_xml, truth_project_node,
};
use crate::unify::project_document;

/// 比对一个目录型多文件 fixture。
pub(crate) fn compare_multifile_fixture(
    fixture: &str,
    path: &Path,
    with_timestamps: bool,
) -> Result<CompareReport, String> {
    let loaded = load_multifile(path).map_err(|err| format!("cannot load {fixture}: {err}"))?;
    let loaded_doc = project_document(&loaded.document, "multifile", with_timestamps);
    let truth_doc = truth_multifile_document(path, with_timestamps)?;
    diff_and_report(fixture, "multifile", &truth_doc, &loaded_doc)
}

// ---------------------------------------------------------------------------
// 真值侧：独立目录 walker。
// ---------------------------------------------------------------------------

/// walker 累积的 canonical 条目。
struct TruthWalk {
    nodes: Vec<(i64, Value)>,
    codeboxes: Vec<(i64, i64, Value)>,
    grids: Vec<(i64, i64, Value)>,
    images: Vec<(i64, i64, Value)>,
    children: Vec<(i64, i64, i64, Value)>,
}

fn truth_multifile_document(root: &Path, with_timestamps: bool) -> Result<Value, String> {
    let mut state = TruthWalk {
        nodes: Vec::new(),
        codeboxes: Vec::new(),
        grids: Vec::new(),
        images: Vec::new(),
        children: Vec::new(),
    };
    walk_dir(&mut state, root, 0, with_timestamps)?;

    let bookmarks = read_bookmarks(root);

    state.nodes.sort_by_key(|(id, _)| *id);
    sort_anchored(&mut state.codeboxes);
    sort_anchored(&mut state.grids);
    sort_anchored(&mut state.images);
    state
        .children
        .sort_by_key(|(father, sequence, node, _)| (*father, *sequence, *node));

    Ok(json!({
        "storage_kind": "multifile",
        "nodes": state.nodes.into_iter().map(|(_, value)| value).collect::<Vec<_>>(),
        "codeboxes": state.codeboxes.into_iter().map(|(_, _, value)| value).collect::<Vec<_>>(),
        "grids": state.grids.into_iter().map(|(_, _, value)| value).collect::<Vec<_>>(),
        "images": state.images.into_iter().map(|(_, _, value)| value).collect::<Vec<_>>(),
        "children": state.children.into_iter().map(|(_, _, _, value)| value).collect::<Vec<_>>(),
        "bookmarks": bookmarks.into_iter().map(|(_, _, value)| value).collect::<Vec<_>>(),
    }))
}

/// 递归遍历一个节点目录：按 `subnodes.lst` 顺序挂载子节点。
fn walk_dir(
    state: &mut TruthWalk,
    dir: &Path,
    father_id: i64,
    with_timestamps: bool,
) -> Result<(), String> {
    let index_path = dir.join("subnodes.lst");
    let ids = read_id_list(&index_path)?;
    for (sequence, id) in ids.iter().enumerate() {
        let node_dir = dir.join(id.to_string());
        let xml_path = node_dir.join("node.xml");
        let xml_text = std::fs::read_to_string(&xml_path)
            .map_err(|err| format!("cannot read {xml_path:?}: {err}"))?;
        let element = parse_node_truth(&xml_text, *id)?;
        let master_id = parse_master_id(element.attr("master_id"));

        state.children.push((
            father_id,
            i64::try_from(sequence + 1).unwrap_or(i64::MAX),
            *id,
            json!({
                "node_id": id,
                "father_id": father_id,
                "sequence": i64::try_from(sequence + 1).unwrap_or(i64::MAX),
                "master_id": master_id,
            }),
        ));

        if master_id == 0 {
            let projection = truth_project_node(&element, *id, with_timestamps, Some(&node_dir))?;
            state.nodes.push((*id, projection.node));
            state.codeboxes.extend(projection.codeboxes);
            state.grids.extend(projection.grids);
            state.images.extend(projection.images);
        }

        let child_index = node_dir.join("subnodes.lst");
        if child_index.is_file() {
            walk_dir(state, &node_dir, *id, with_timestamps)?;
        }
    }
    Ok(())
}

/// 解析节点 XML 为真值 `<node>` 元素；解析失败时按 header-only 兜底语义构造。
fn parse_node_truth(xml_text: &str, node_id: i64) -> Result<TruthNode, String> {
    match parse_truth_xml(xml_text) {
        Ok(root) => root
            .elements()
            .find(|element| element.name == "node")
            .cloned()
            .ok_or_else(|| format!("node {node_id}: missing <node> element")),
        Err(_) => fallback_node(xml_text, node_id),
    }
}

/// Header-only 兜底：提取 `<node ...>` 开标签属性，丢弃原 `readonly` 并强制
/// `readonly="1"`，正文替换为单个 `PARSING ERROR` 纯文本块（对齐 T1.6 冻结语义）。
fn fallback_node(xml_text: &str, node_id: i64) -> Result<TruthNode, String> {
    let Some(node_start) = xml_text.find("<node") else {
        return Err(format!("node {node_id}: header fallback: no <node> tag"));
    };
    let Some(open_end) = xml_text[node_start..].find('>') else {
        return Err(format!(
            "node {node_id}: header fallback: unterminated <node> tag"
        ));
    };
    let attr_text = xml_text[node_start + "<node".len()..node_start + open_end].trim();
    let mut attrs: Vec<(String, String)> = attr_tokens(attr_text)
        .into_iter()
        .filter(|(name, _)| !name.eq_ignore_ascii_case("readonly"))
        .collect();
    attrs.push(("readonly".to_owned(), "1".to_owned()));
    let rich_text = TruthNode {
        name: "rich_text".to_owned(),
        attrs: Vec::new(),
        children: vec![TruthChild::Text("PARSING ERROR".to_owned())],
        raw_xml: None,
    };
    Ok(TruthNode {
        name: "node".to_owned(),
        attrs,
        children: vec![TruthChild::Element(rich_text)],
        raw_xml: None,
    })
}

/// 解析 CSV 节点 id 列表：空白容忍、空 token 跳过；非法 / 非正 id 报错。
fn read_id_list(path: &Path) -> Result<Vec<i64>, String> {
    let text =
        std::fs::read_to_string(path).map_err(|err| format!("cannot read {path:?}: {err}"))?;
    let mut out = Vec::new();
    for token in text.split(',') {
        let token = token.trim();
        if token.is_empty() {
            continue;
        }
        let Some(id) = parse_i64_opt(token) else {
            return Err(format!("invalid CSV token '{token}' in {path:?}"));
        };
        if id <= 0 {
            return Err(format!("invalid CSV token '{token}' in {path:?}"));
        }
        out.push(id);
    }
    Ok(out)
}

/// 书签：可选 CSV，去重、过滤非正 id，保序；sequence 1-based。
fn read_bookmarks(root: &Path) -> Vec<(i64, i64, Value)> {
    let path = root.join("bookmarks.lst");
    let mut out = Vec::new();
    let Ok(text) = std::fs::read_to_string(&path) else {
        return out;
    };
    let mut seen = HashSet::new();
    for token in text.split(',') {
        let token = token.trim();
        if token.is_empty() {
            continue;
        }
        let Some(id) = parse_i64_opt(token) else {
            continue;
        };
        if id <= 0 || !seen.insert(id) {
            continue;
        }
        let sequence = i64::try_from(out.len() + 1).unwrap_or(i64::MAX);
        out.push((id, sequence, json!({"node_id": id, "sequence": sequence})));
    }
    out
}

fn parse_master_id(raw: Option<&str>) -> i64 {
    raw.and_then(parse_i64_opt)
        .filter(|id| *id > 0)
        .unwrap_or(0)
}

/// 拆分开标签属性串为 `(name, unquoted value)`，引号外空白分隔。
fn attr_tokens(attrs: &str) -> Vec<(String, String)> {
    let bytes = attrs.as_bytes();
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < bytes.len() {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let start = i;
        let mut in_quotes: Option<u8> = None;
        while i < bytes.len() {
            let byte = bytes[i];
            if let Some(quote) = in_quotes {
                if byte == quote {
                    in_quotes = None;
                }
            } else if byte == b'"' || byte == b'\'' {
                in_quotes = Some(byte);
            } else if byte.is_ascii_whitespace() {
                break;
            }
            i += 1;
        }
        let token = &attrs[start..i];
        let Some(eq) = token.find('=') else {
            if !token.is_empty() {
                out.push((token.to_owned(), String::new()));
            }
            continue;
        };
        let name = token[..eq].trim().to_owned();
        let raw_value = token[eq + 1..].trim().trim_end_matches('/');
        let value = raw_value.trim_matches(|ch: char| ch == '"' || ch == '\'');
        out.push((name, value.to_owned()));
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
    use std::fs;

    fn copy_tree(src: &Path, dst: &Path) -> std::io::Result<()> {
        fs::create_dir_all(dst)?;
        for entry in fs::read_dir(src)? {
            let entry = entry?;
            let target = dst.join(entry.file_name());
            if entry.file_type()?.is_dir() {
                copy_tree(&entry.path(), &target)?;
            } else {
                fs::copy(entry.path(), &target)?;
            }
        }
        Ok(())
    }

    #[test]
    fn multifile_fixtures_zero_diff() {
        for fixture in ["test_папка", "SourCherry"] {
            let report = crate::compare::compare_fixture(fixture, false)
                .expect("multifile compare succeeds");
            assert!(report.exact, "{fixture}: {:#?}", report.differences);
            assert_eq!(report.difference_count, 0, "{fixture}");
        }
    }

    #[test]
    fn sourcherry_header_fallback_semantics() {
        let loaded = load_multifile(crate::resolve_fixture("SourCherry")).expect("loads");
        let node = loaded
            .document
            .node(ct_core::NodeId::new(113))
            .expect("node 113");
        assert_eq!(node.content.plain_text(), "PARSING ERROR");
        assert!(node.data.is_ro_bits().bits() & 1 != 0, "readonly forced");

        let truth = truth_multifile_document(&crate::resolve_fixture("SourCherry"), false)
            .expect("truth document");
        let truth_node = truth["nodes"]
            .as_array()
            .expect("nodes")
            .iter()
            .find(|node| node["node_id"] == json!(113))
            .expect("node 113 in truth");
        assert_eq!(truth_node["name"], json!("ChatGPT"));
        assert_eq!(truth_node["txt"], json!("PARSING ERROR"));
        assert_eq!(truth_node["is_ro"]["is_readonly"], json!(true));
    }

    #[test]
    fn multifile_truth_tamper_is_detected() {
        let source = crate::resolve_fixture("test_папка");
        let dir = tempfile::tempdir().expect("tempdir");
        let dst = dir.path().join("test_папка");
        copy_tree(&source, &dst).expect("copy fixture tree");
        let node_xml = dst.join("1").join("node.xml");
        let text = fs::read_to_string(&node_xml).expect("read node.xml");
        let tampered = text.replace("name=\"йцукенгшщз\"", "name=\"TAMPERED\"");
        assert_ne!(text, tampered, "tamper anchor must match fixture");
        fs::write(&node_xml, tampered).expect("write tampered node.xml");

        // 真值读原始目录，加载侧读篡改副本，两侧独立可检出差异。
        let truth = truth_multifile_document(&source, false).expect("truth document");
        let loaded = load_multifile(&dst).expect("tampered directory loads");
        let loaded_doc = project_document(&loaded.document, "multifile", false);
        let mut differences = Vec::new();
        crate::compare::diff_values("", &truth, &loaded_doc, &mut differences);
        assert!(!differences.is_empty(), "tampered multifile must differ");
        assert!(
            differences
                .iter()
                .any(|diff| diff.pointer.ends_with("/name")),
            "expected a name difference, got {differences:?}"
        );
    }
}

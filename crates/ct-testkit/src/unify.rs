//! 共享的 canonical 投影辅助、fixture 发现与全量汇总报告。
//!
//! 本模块只承载两侧（加载侧 / 真值侧）都复用的纯函数投影与常量，不调用
//! `ct-storage` 读取器；存储读取与独立真值分别由各格式模块完成。

use std::io;
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::{Value, json};

use ct_core::{
    AnchorExpandedState, AnchoredObject, Block, Document, Justification, NodeContent, NodeData,
    NodeId, SpanStyle, Table, TextSpan,
};

use crate::sha256_bytes;

/// 上游测试口令（仅测试常量，见 `crypt-container.md` §6）。
pub const TEST_PASSWORD: &str = "7zr";

/// 参与全量比对的存储格式。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FixtureKind {
    /// 单文件 SQLite `.ctb`。
    Ctb,
    /// 单文件 XML `.ctd`。
    Ctd,
    /// 加密容器 `.ctx`（内层 `.ctb`）。
    Ctx,
    /// 加密容器 `.ctz`（内层 `.ctd`）。
    Ctz,
    /// 目录型多文件存储。
    Multifile,
}

impl FixtureKind {
    /// Canonical 报告 token（与 `StorageKind::as_str` 一致）。
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ctb => "ctb",
            Self::Ctd => "ctd",
            Self::Ctx => "ctx",
            Self::Ctz => "ctz",
            Self::Multifile => "multifile",
        }
    }

    /// 按路径扩展名判定；目录由调用方另行识别为 [`Self::Multifile`]。
    #[must_use]
    pub fn from_path(path: &Path) -> Option<Self> {
        let extension = path.extension()?.to_str()?.to_ascii_lowercase();
        Some(match extension.as_str() {
            "ctb" => Self::Ctb,
            "ctd" => Self::Ctd,
            "ctx" => Self::Ctx,
            "ctz" => Self::Ctz,
            _ => return None,
        })
    }
}

/// 一个待比对 fixture 的定位信息。
#[derive(Debug, Clone)]
pub struct FixtureEntry {
    /// 相对于 fixtures 目录的稳定路径（POSIX 分隔符）。
    pub rel: String,
    /// 实际文件 / 目录路径。
    pub path: PathBuf,
    /// 存储格式。
    pub kind: FixtureKind,
}

/// 全量汇总报告 JSON（字段顺序固定）。
#[derive(Debug, Clone, Serialize)]
pub struct SummaryReport {
    /// 汇总 schema 版本。
    pub schema_version: u32,
    /// 是否保留原始时间戳。
    pub with_timestamps: bool,
    /// 纳入汇总的 fixture 数量。
    pub fixture_count: usize,
    /// 全部 fixture 是否 exact。
    pub exact: bool,
    /// 全部 fixture 的差异总数。
    pub difference_count: usize,
    /// 各 fixture 报告（稳定顺序）。
    pub fixtures: Vec<crate::compare::CompareReport>,
}

/// 发现 fixtures 目录下全部存储 fixture。
///
/// 文件按扩展名 `ctb|ctd|ctx|ctz` 识别；目录型多文件以根目录存在
/// `subnodes.lst` 识别。`include_multifile` 为 `false` 时跳过目录 fixture
/// （T1.6 尚未合并前的阶段一）。导入素材目录（`KeepNote`/`ZimWiki` 等）
/// 不含 `subnodes.lst`，自然被排除。
pub fn discover_fixtures(include_multifile: bool) -> io::Result<Vec<FixtureEntry>> {
    let root = crate::fixtures_dir();
    let mut out = Vec::new();
    collect_fixtures(&root, &root, &mut out, include_multifile)?;
    out.sort_by(|a, b| a.rel.cmp(&b.rel));
    Ok(out)
}

fn collect_fixtures(
    root: &Path,
    dir: &Path,
    out: &mut Vec<FixtureEntry>,
    include_multifile: bool,
) -> io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        let path = entry.path();
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with('.') {
            continue;
        }
        if file_type.is_dir() {
            if include_multifile && path.join("subnodes.lst").is_file() {
                let rel = rel_path(root, &path)?;
                out.push(FixtureEntry {
                    rel,
                    path,
                    kind: FixtureKind::Multifile,
                });
            } else {
                collect_fixtures(root, &path, out, include_multifile)?;
            }
        } else if let Some(kind) = FixtureKind::from_path(&path) {
            let rel = rel_path(root, &path)?;
            out.push(FixtureEntry { rel, path, kind });
        }
    }
    Ok(())
}

fn rel_path(root: &Path, path: &Path) -> io::Result<String> {
    let rel = path.strip_prefix(root).map_err(io::Error::other)?;
    let rel = rel
        .to_str()
        .ok_or_else(|| io::Error::other("fixture path is not valid UTF-8"))?;
    Ok(rel.replace('\\', "/"))
}

/// 时间戳归一化：未显式保留时输出字面量 `<TS>`。
pub(crate) fn timestamp_json(value: i64, with_timestamps: bool) -> Value {
    if with_timestamps {
        json!(value)
    } else {
        json!("<TS>")
    }
}

/// 把 `NodeContent` 的 blocks/spans 投影为 canonical JSON。
///
/// 两侧加载模型与独立真值都经过同一投影函数序列化，避免投影口径漂移。
#[must_use]
pub fn blocks_json(content: &NodeContent) -> Value {
    blocks_slice_json(&content.blocks)
}

/// 序列化一组 [`Block`]。
#[must_use]
pub fn blocks_slice_json(blocks: &[Block]) -> Value {
    json!(
        blocks
            .iter()
            .map(|block| json!({
                "justification": block.justification.map(Justification::as_str),
                "spans": block.spans.iter().map(span_json).collect::<Vec<Value>>(),
            }))
            .collect::<Vec<Value>>()
    )
}

fn span_json(span: &TextSpan) -> Value {
    json!({
        "text": span.text,
        "style": style_json(&span.style),
    })
}

/// 序列化 [`SpanStyle`] 为 canonical 样式对象。
#[must_use]
pub fn style_json(style: &SpanStyle) -> Value {
    json!({
        "weight": style.weight.map(|_| "heavy"),
        "italic": style.italic,
        "underline": style.underline,
        "strikethrough": style.strikethrough,
        "scale": style.scale.map(|scale| scale.as_str()),
        "indent": style.indent,
        "family": style.family.map(|family| family.as_str()),
        "foreground": style.foreground,
        "background": style.background,
        "invisible": style.invisible,
        "link": style.link,
    })
}

const LATEX_SPECIAL_FILENAME: &str = "__ct_special.tex";

/// 把 `ct-core` Document 模型投影为 canonical document JSON（加载侧）。
///
/// 共享节点不出现在 `nodes`/锚点集合中，但计入 `children`（与 ctd-schema §5 口径一致）。
#[must_use]
pub fn project_document(doc: &Document, storage_kind: &str, with_timestamps: bool) -> Value {
    let mut nodes = Vec::new();
    let mut codeboxes = Vec::new();
    let mut grids = Vec::new();
    let mut images = Vec::new();
    let mut children = Vec::new();

    for (id, entry) in doc.tree.nodes() {
        if entry.shared_master_id.is_none() {
            nodes.push(node_json(id, &entry.data, &entry.content, with_timestamps));
        }
        let parent = doc.tree.parent_of(id).expect("model tree parent");
        let sequence = doc.tree.sequence_of(id).expect("model tree sequence");
        let master_id = entry.shared_master_id.map_or(0, NodeId::raw);
        children.push((
            parent.raw(),
            sequence,
            id.raw(),
            json!({
                "node_id": id.raw(),
                "father_id": parent.raw(),
                "sequence": sequence,
                "master_id": master_id,
            }),
        ));

        if entry.shared_master_id.is_some() {
            continue;
        }
        let node_id = id.raw();
        for anchor in &entry.content.anchors {
            let offset = anchor.char_offset() as i64;
            let justification = anchor.justification().as_str();
            match anchor {
                AnchoredObject::CodeBox(box_) => codeboxes.push((
                    node_id,
                    offset,
                    json!({
                        "node_id": node_id,
                        "offset": offset,
                        "justification": justification,
                        "txt": box_.text,
                        "syntax": box_.syntax,
                        "width": box_.width,
                        "height": box_.height,
                        "is_width_pix": box_.width_in_pixels,
                        "do_highl_bra": box_.highlight_brackets,
                        "do_show_linenum": box_.show_line_numbers,
                    }),
                )),
                AnchoredObject::TableHeavy(table) => grids.push((
                    node_id,
                    offset,
                    grid_json(node_id, offset, justification, table, false),
                )),
                AnchoredObject::TableLight(table) => grids.push((
                    node_id,
                    offset,
                    grid_json(node_id, offset, justification, table, true),
                )),
                AnchoredObject::ImagePng(png) => images.push((
                    node_id,
                    offset,
                    image_json(
                        node_id,
                        offset,
                        justification,
                        "png",
                        "",
                        "none",
                        "",
                        &png.link,
                        &png.png,
                        None,
                        with_timestamps,
                    ),
                )),
                AnchoredObject::ImageAnchor(anchor) => images.push((
                    node_id,
                    offset,
                    image_json(
                        node_id,
                        offset,
                        justification,
                        "anchor",
                        &anchor.anchor_name,
                        anchor_state(
                            &anchor.anchor_name,
                            anchor.state == AnchorExpandedState::Collapsed,
                        ),
                        "",
                        "",
                        &[],
                        None,
                        with_timestamps,
                    ),
                )),
                AnchoredObject::ImageLatex(latex) => images.push((
                    node_id,
                    offset,
                    image_json(
                        node_id,
                        offset,
                        justification,
                        "latex",
                        "",
                        "none",
                        LATEX_SPECIAL_FILENAME,
                        "",
                        latex.latex.as_bytes(),
                        None,
                        with_timestamps,
                    ),
                )),
                AnchoredObject::ImageEmbFile(file) => images.push((
                    node_id,
                    offset,
                    image_json(
                        node_id,
                        offset,
                        justification,
                        "embfile",
                        "",
                        "none",
                        &file.file_name,
                        "",
                        &file.blob,
                        Some(file.time),
                        with_timestamps,
                    ),
                )),
                AnchoredObject::Link(link) => images.push((
                    node_id,
                    offset,
                    image_json(
                        node_id,
                        offset,
                        justification,
                        "png",
                        "",
                        "none",
                        "",
                        &link.target,
                        &[],
                        None,
                        with_timestamps,
                    ),
                )),
            }
        }
    }

    sort_anchored(&mut codeboxes);
    sort_anchored(&mut grids);
    sort_anchored(&mut images);
    children.sort_by_key(|(father, sequence, node, _)| (*father, *sequence, *node));

    let mut bookmarks = doc
        .sorted_bookmarks()
        .iter()
        .map(|bookmark| {
            (
                bookmark.node_id.raw(),
                bookmark.sequence,
                json!({"node_id": bookmark.node_id.raw(), "sequence": bookmark.sequence}),
            )
        })
        .collect::<Vec<_>>();
    bookmarks.sort_by_key(|(node_id, sequence, _)| (*node_id, *sequence));

    json!({
        "storage_kind": storage_kind,
        "nodes": nodes,
        "codeboxes": codeboxes.into_iter().map(|(_, _, value)| value).collect::<Vec<Value>>(),
        "grids": grids.into_iter().map(|(_, _, value)| value).collect::<Vec<Value>>(),
        "images": images.into_iter().map(|(_, _, value)| value).collect::<Vec<Value>>(),
        "children": children.into_iter().map(|(_, _, _, value)| value).collect::<Vec<Value>>(),
        "bookmarks": bookmarks.into_iter().map(|(_, _, value)| value).collect::<Vec<Value>>(),
    })
}

fn node_json(id: NodeId, data: &NodeData, content: &ct_core::NodeContent, with_ts: bool) -> Value {
    let is_ro = data.is_ro_bits().bits() as i64;
    let is_richtxt = data.is_richtxt_bits().bits() as i64;
    let level = data.level_bits().bits() as i64;
    json!({
        "node_id": id.raw(),
        "name": data.name,
        "txt": content.plain_text(),
        "syntax": data.syntax,
        "tags": data.tags,
        "is_ro": {
            "raw": is_ro,
            "custom_icon_id": (is_ro >> 1) & 0xFFFF_FFFF,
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
        "has_codebox": content.has_codebox(),
        "has_table": content.has_table(),
        "has_image": content.has_image(),
        "level": {
            "raw": level,
            "exclude_child_from_search": ((level >> 1) & 1) != 0,
            "exclude_me_from_search": (level & 1) != 0,
        },
        "ts_creation": timestamp_json(data.ts_creation, with_ts),
        "ts_lastsave": timestamp_json(data.ts_last_save, with_ts),
        "blocks": blocks_json(content),
    })
}

fn grid_json(
    node_id: i64,
    offset: i64,
    justification: &str,
    table: &Table,
    is_light: bool,
) -> Value {
    json!({
        "node_id": node_id,
        "offset": offset,
        "justification": justification,
        "txt": table.text,
        "col_min": table.col_min,
        "col_max": table.col_max,
        "is_light": is_light,
    })
}

#[allow(clippy::too_many_arguments)]
fn image_json(
    node_id: i64,
    offset: i64,
    justification: &str,
    kind: &str,
    anchor: &str,
    state: &str,
    filename: &str,
    link: &str,
    blob: &[u8],
    time: Option<i64>,
    with_timestamps: bool,
) -> Value {
    let (blob_sha256, blob_len) = if blob.is_empty() {
        (String::new(), 0)
    } else {
        (sha256_bytes(blob), blob.len())
    };
    json!({
        "node_id": node_id,
        "offset": offset,
        "justification": justification,
        "kind": kind,
        "anchor": anchor,
        "state": state,
        "filename": filename,
        "link": link,
        "blob_sha256": blob_sha256,
        "blob_len": blob_len,
        "time": timestamp_json(time.unwrap_or(0), with_timestamps),
    })
}

/// 锚点折叠状态：非标题锚点恒为 `none`；标题锚点按 collapsed 标记区分。
pub(crate) fn anchor_state(name: &str, collapsed: bool) -> &'static str {
    if !is_header_anchor_name(name) {
        "none"
    } else if collapsed {
        "collapsed"
    } else {
        "expanded"
    }
}

/// 标题锚点名形如 `h1-1`：`h` + 1..6 + `-` + 至少一位数字。
pub(crate) fn is_header_anchor_name(name: &str) -> bool {
    let Some(rest) = name.strip_prefix('h') else {
        return false;
    };
    let Some((level, suffix)) = rest.split_once('-') else {
        return false;
    };
    matches!(level.as_bytes(), [b'1'..=b'6'])
        && !suffix.is_empty()
        && suffix.bytes().all(|byte| byte.is_ascii_digit())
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

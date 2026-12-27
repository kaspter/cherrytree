//! HTML 导出器（T3.3）：目录模式与单文件模式，对齐上游 `CtExport2Html`。
//!
//! 规格：`docs/rust/spec/html-export.md` v1.0。本模块只消费 `ct_core::Document`；
//! 文档加载/解密由 `ct-storage` 与 T3.6 组装层负责。纯渲染函数（`render_node_page`、
//! `render_index_page`）不触碰磁盘、不读环境变量；IO 落盘只在 `export_html_dir`。

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use ct_core::{
    AnchoredObject, Document, Justification, NodeContent, NodeEntry, NodeId, NodeTree,
    PLAIN_TEXT_SYNTAX, RICH_TEXT_SYNTAX, SpanStyle, Table,
};
use ct_format::LinkTarget;
use quick_xml::Reader;
use quick_xml::events::Event;
use sha2::{Digest, Sha256};
use thiserror::Error;

// ---------------------------------------------------------------------------
// 公开类型（spec §1）
// ---------------------------------------------------------------------------

/// HTML 导出选项；字段默认值对齐上游 headless 自动路径。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HtmlExportOptions {
    /// 导出整棵树（`None`）或指定子树；`roots` 为节点 id 列表。
    pub roots: Option<Vec<NodeId>>,
    /// `include_subnodes=false` 时只导出根节点本身。
    pub include_subnodes: bool,
    /// 目录模式：每节点页是否输出 `<h1 class='title …'>` 标题。
    pub include_node_name: bool,
    /// 目录模式：index 页使用左右双栏 + iframe。
    pub index_in_page: bool,
    /// 单文件模式（上游 `--export_single_file`）。
    pub single_file: bool,
    /// 输出目录已存在时：true 先清空该导出目录再重建；false 自动递增后缀。
    pub overwrite: bool,
    /// 文档源文件 basename（含扩展名），写入 `<title>` 与导出目录名；不含路径分隔符。
    pub document_basename: String,
}

impl Default for HtmlExportOptions {
    fn default() -> Self {
        Self {
            roots: None,
            include_subnodes: true,
            include_node_name: true,
            index_in_page: true,
            single_file: false,
            overwrite: false,
            document_basename: String::new(),
        }
    }
}

/// 一个已写出的导出产物（相对导出根目录，POSIX `/` 分隔，UTF-8）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportedFile {
    /// 相对路径，如 `b--c_3.html`、`images/5-1.png`。
    pub rel_path: String,
    /// 文件字节数。
    pub size: u64,
    /// SHA-256 小写 hex；空字节也计算。
    pub sha256: String,
}

/// HTML 导出报告：清单、节点页文件名表、资源归属。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HtmlExportReport {
    /// 全部写出文件，按 rel_path 字典序排序。
    pub files: Vec<ExportedFile>,
    /// 节点页文件名表（目录模式）：`(node_id, 相对 html 路径)`。
    pub node_pages: Vec<(NodeId, String)>,
    /// 内嵌图片清单（`images/<id>-<n>.png` 与来源节点 id / 序号）。
    pub images: Vec<(NodeId, String)>,
    /// 内嵌文件清单（`EmbeddedFiles/<id>-<filename>`）。
    pub embedded_files: Vec<(NodeId, String)>,
}

/// HTML 导出错误。
///
/// 保持 `Clone + Send + Sync + 'static`（spec §1.6）；`std::io::Error` 非 `Clone`，
/// 故 Io 分支经 `Arc` 装箱（与 `ct_storage::ConfigError` 同一既有模式）。
#[derive(Debug, Clone, Error)]
pub enum HtmlExportError {
    /// 输出路径父级不可创建 / 目标路径存在但不是目录。
    #[error("invalid output path: {0}")]
    InvalidOutputPath(String),
    /// 选项非法：`document_basename` 为空或含路径分隔符；`roots` 含树中不存在的节点 id。
    #[error("invalid options: {0}")]
    InvalidOptions(String),
    /// IO 落盘失败（目录创建、文件写、flush、rename）；底层错误经 `Arc` 装箱以保留 `Clone`。
    #[error("io: {source}")]
    Io {
        /// 底层 I/O 错误。
        #[source]
        source: Arc<std::io::Error>,
    },
    /// 文档模型不支持导出（如锚点类型在 M3 无渲染实现）。
    #[error("unsupported: {0}")]
    Unsupported(String),
}

impl From<std::io::Error> for HtmlExportError {
    fn from(source: std::io::Error) -> Self {
        Self::Io {
            source: Arc::new(source),
        }
    }
}

// ---------------------------------------------------------------------------
// 静态资源（spec §2.6 / §5.3）
// ---------------------------------------------------------------------------

/// 上游 `data/styles4.css`（4654 B，SHA-256 `c51b7d57…2720fb4`）。
const ASSET_STYLES: &[u8] = include_bytes!("../assets/styles4.css");
/// 上游 `data/script3.js`（2533 B，SHA-256 `b4e14caa…2086ad3`）。
const ASSET_SCRIPT: &[u8] = include_bytes!("../assets/script3.js");
/// 上游 `icons/ct_home.svg`（6322 B，SHA-256 `ceb9b82d…10a1cbfcda3107`）。
const ASSET_HOME: &[u8] = include_bytes!("../assets/ct_home.svg");
/// LaTeX 回退占位位图（1×1 透明 PNG；上游 `ct_warning` 位图字节无法在 M3 复现，
/// 见 spec §6.3 与任务报告中的位图差异登记）。
const ASSET_TEX_PLACEHOLDER: &[u8] = include_bytes!("../assets/tex_placeholder.png");

/// HTML 页面骨架（上游 `HTML_HEADER` / `HTML_FOOTER`，`ct_export2html.h`）。
const HTML_HEADER: &str = "<!doctype html>\n<html>\n<head>\n  <meta http-equiv=\"content-type\" content=\"text/html; charset=utf-8\">\n  <title>{title}</title>\n  <meta name=\"generator\" content=\"CherryTree\">\n  <link rel=\"stylesheet\" href=\"res/styles4.css\" type=\"text/css\" />\n</head>\n<body>\n";
const HTML_FOOTER: &str = "\n</body>\n</html>\n";

// ---------------------------------------------------------------------------
// 内部小工具
// ---------------------------------------------------------------------------

/// 小写 hex SHA-256。
fn sha256_hex(data: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(data);
    let digest = hasher.finalize();
    let mut out = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write as _;
        let _ = write!(out, "{b:02x}");
    }
    out
}

/// XML 实体转义（上游 `str::xml_escape`）：`& " ' < >`。
fn xml_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(ch),
        }
    }
    out
}

/// 文件名消毒（上游 `clean_from_chars_not_for_filename`，spec §2.2）。
///
/// `/`、`\` → `-`；`* ? : < > | " \n \r` 删除；空格 → `_`；首尾 trim；其余字符
/// （含 Unicode、`-().,`）保留。`#` 在消毒之后替换为 `~`。
fn sanitize_filename(input: &str) -> String {
    let mut cleaned = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '/' | '\\' | '`' => cleaned.push('-'),
            '*' | '?' | ':' | '<' | '>' | '|' | '"' | '\n' | '\r' => {}
            _ => cleaned.push(ch),
        }
    }
    // 上游顺序：先 trim，再把剩余空格转为下划线，最后 `#` → `~`。
    let trimmed = cleaned.trim_matches(|c: char| c.is_whitespace());
    trimmed.replace(' ', "_").replace('#', "~")
}

/// 字符的 UTF-16 码元数：BMP 字符记 1，补充平面字符记 2。
fn utf16_units(ch: char) -> usize {
    1 + usize::from(ch > '\u{FFFF}')
}

/// UTF-16 码元长度（BMP = 1，补充平面 = 2）。
fn utf16_len(text: &str) -> usize {
    text.chars().map(utf16_units).sum::<usize>()
}

/// 超长文件名保留尾部（上游 `utf8_truncate`，keep_tail）。上限 142 UTF-16 码元。
fn truncate_tail(text: &str, max_units: usize) -> String {
    if utf16_len(text) <= max_units {
        return text.to_owned();
    }
    let mut out = String::new();
    let mut units = 0usize;
    for ch in text.chars().rev() {
        let u = utf16_units(ch);
        if units + u > max_units {
            break;
        }
        out.insert(0, ch);
        units += u;
    }
    out
}

/// 解析 `#rrggbb` / `#rrrgggbbb` / `#rgb` 为 `(r, g, b)`；失败返回 `None`。
fn parse_rgb(raw: &str) -> Option<(u16, u16, u16, bool)> {
    let hex = raw.strip_prefix('#').unwrap_or(raw);
    let hex: &str = hex.trim_start_matches("rgb");
    let digits: String = hex.chars().filter(|c| c.is_ascii_hexdigit()).collect();
    match digits.len() {
        12 => {
            let r = u16::from_str_radix(&digits[0..4], 16).ok()?;
            let g = u16::from_str_radix(&digits[4..8], 16).ok()?;
            let b = u16::from_str_radix(&digits[8..12], 16).ok()?;
            Some((r, g, b, true))
        }
        6 => {
            let r = u16::from_str_radix(&digits[0..2], 16).ok()?;
            let g = u16::from_str_radix(&digits[2..4], 16).ok()?;
            let b = u16::from_str_radix(&digits[4..6], 16).ok()?;
            Some((r, g, b, false))
        }
        3 => {
            let r = u16::from_str_radix(&digits[0..1], 16).ok()?;
            let g = u16::from_str_radix(&digits[1..2], 16).ok()?;
            let b = u16::from_str_radix(&digits[2..3], 16).ok()?;
            Some((r * 17, g * 17, b * 17, false))
        }
        _ => None,
    }
}

/// 近白前景反色（上游 `rgb_to_no_white`），随后归一化为 `#rrggbb`（上游
/// `get_rgb24str_from_str_any`）。前景才走反色；背景只归一化。
fn normalize_color(raw: &str, invert_near_white: bool) -> String {
    let Some((mut r, mut g, mut b, sixteen)) = parse_rgb(raw) else {
        return raw.to_owned();
    };
    if invert_near_white {
        let (max, sum) = if sixteen {
            (u16::MAX, r as u32 + g as u32 + b as u32)
        } else {
            (255u16, r as u32 + g as u32 + b as u32)
        };
        if sum > (2.2_f64 * u32::from(max) as f64) as u32 {
            r = max - r;
            g = max - g;
            b = max - b;
        }
    }
    if sixteen {
        r >>= 8;
        g >>= 8;
        b >>= 8;
    }
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// 对齐样式（上游 `_get_object_alignment_string`）。
fn align_style(just: Justification) -> &'static str {
    match just {
        Justification::Center => "margin-left:auto;margin-right:auto",
        Justification::Right => "margin-left:auto",
        Justification::Left | Justification::Fill => "display:inline-table",
    }
}

/// 取节点自身（共享节点回指主节点）的内容与显示名；树中缺失时返回 `None`（不 panic）。
fn resolve_node(doc: &Document, id: NodeId) -> Option<(NodeId, &NodeEntry)> {
    let entry = doc.node(id)?;
    match entry.shared_master_id {
        Some(master) => {
            if let Some(master_entry) = doc.node(master) {
                Some((master, master_entry))
            } else {
                Some((id, entry))
            }
        }
        None => Some((id, entry)),
    }
}

// ---------------------------------------------------------------------------
// 文件名 / 层级名
// ---------------------------------------------------------------------------

/// 节点 HTML 文件名（spec §2.2）：祖先名以 `--` 连接 + `_<id>.html` + 消毒 + 尾部截断。
fn node_html_filename(tree: &NodeTree, id: NodeId) -> String {
    let leaf = tree
        .get(id)
        .map(|e| e.data.name.trim().to_owned())
        .unwrap_or_else(|| format!("node_{}", id.raw()));
    let mut names: Vec<String> = vec![leaf];
    let mut cursor = id;
    while let Ok(parent) = tree.parent_of(cursor) {
        if parent.is_root() {
            break;
        }
        if let Some(parent_entry) = tree.get(parent) {
            names.push(parent_entry.data.name.trim().to_owned());
        }
        cursor = parent;
    }
    names.reverse();
    let hierarchical = format!("{}_{}.html", names.join("--"), id.raw());
    let cleaned = sanitize_filename(&hierarchical);
    truncate_tail(&cleaned, 142)
}

/// 节点在树中的深度（根节点为 1）。
fn node_depth(tree: &NodeTree, id: NodeId) -> usize {
    let mut depth = 1usize;
    let mut cursor = id;
    while let Ok(parent) = tree.parent_of(cursor) {
        if parent.is_root() {
            break;
        }
        depth += 1;
        cursor = parent;
    }
    depth
}

// ---------------------------------------------------------------------------
// 链接重写（spec §4.6）
// ---------------------------------------------------------------------------

/// 把 `LinkTarget` 解析为 href；目标缺失返回空串（不包 `<a>`）。
fn resolve_href(
    raw_link: &str,
    filename_map: &BTreeMap<NodeId, String>,
    single_file: bool,
) -> String {
    let target = LinkTarget::parse(raw_link);
    match target {
        LinkTarget::Webs { url } => url,
        LinkTarget::File { path } | LinkTarget::Fold { path } => {
            let path = String::from_utf8_lossy(&path).replace('\\', "/");
            format!("file://{path}")
        }
        LinkTarget::Node { node_id, anchor } => {
            let target = NodeId::new(node_id);
            let Some(filename) = filename_map.get(&target) else {
                return String::new();
            };
            match anchor {
                Some(anchor) => {
                    if single_file {
                        format!("#{anchor}")
                    } else {
                        format!("{filename}#{anchor}")
                    }
                }
                None => {
                    if single_file {
                        format!("#{filename}")
                    } else {
                        filename.clone()
                    }
                }
            }
        }
        LinkTarget::Unknown(_) => String::new(),
    }
}

// ---------------------------------------------------------------------------
// 富文本 span 渲染（spec §4.2）
// ---------------------------------------------------------------------------

/// 一个 span 片段在节点纯文本中的字符区间。
struct SpanPiece {
    start: usize,
    end: usize,
    text: String,
    style: SpanStyle,
}

/// 把节点 blocks 展开为带字符区间的 span 片段序列。
fn collect_pieces(content: &NodeContent) -> Vec<SpanPiece> {
    let mut pieces = Vec::new();
    let mut cursor = 0usize;
    for block in &content.blocks {
        for span in &block.spans {
            let start = cursor;
            cursor += span.text.chars().count();
            pieces.push(SpanPiece {
                start,
                end: cursor,
                text: span.text.clone(),
                style: span.style.clone(),
            });
        }
    }
    pieces
}

/// 渲染单个 span 的样式与文本（上游 `_html_text_serialize`）。
fn render_span(text: &str, style: &SpanStyle, href: &str) -> String {
    let mut attrs: String = String::new();
    let mut bold = false;
    let mut italic = false;
    let mut monospace = false;
    let mut hn: Option<&'static str> = None;
    let mut sup = false;
    let mut sub = false;

    if style.weight.is_some() {
        bold = true;
    }
    if let Some(fore) = &style.foreground {
        attrs.push_str(&format!("color:{};", normalize_color(fore, true)));
    }
    if let Some(bg) = &style.background {
        attrs.push_str(&format!("background-color:{};", normalize_color(bg, false)));
    }
    if style.italic {
        italic = true;
    }
    if style.underline {
        attrs.push_str("text-decoration:underline;");
    }
    if style.strikethrough {
        attrs.push_str("text-decoration:line-through;");
    }
    match style.scale {
        Some(ct_core::TextScale::Sup) => sup = true,
        Some(ct_core::TextScale::Sub) => sub = true,
        Some(ct_core::TextScale::H1) => hn = Some("h1"),
        Some(ct_core::TextScale::H2) => hn = Some("h2"),
        Some(ct_core::TextScale::H3) => hn = Some("h3"),
        Some(ct_core::TextScale::H4) => hn = Some("h4"),
        Some(ct_core::TextScale::H5) => hn = Some("h5"),
        Some(ct_core::TextScale::H6) => hn = Some("h6"),
        Some(ct_core::TextScale::Small) => attrs.push_str("font-size:x-small;"),
        None => {}
    }
    if let Some(indent) = style.indent {
        attrs.push_str(&format!("indent:{indent};"));
    }
    if style.family.is_some() {
        monospace = true;
    }

    let mut tagged = xml_escape(text);
    if let Some(tag) = hn {
        tagged = format!("<{tag}>{tagged}</{tag}>");
    } else if !href.is_empty() {
        tagged = format!("<a href=\"{href}\">{tagged}</a>");
    } else if !attrs.is_empty() {
        if attrs.contains("x-small") {
            tagged = format!("<small>{tagged}</small>");
        } else {
            tagged = format!("<span style=\"{attrs}\">{tagged}</span>");
        }
    }
    if sup {
        tagged = format!("<sup>{tagged}</sup>");
    }
    if sub {
        tagged = format!("<sub>{tagged}</sub>");
    }
    if monospace {
        tagged = format!("<code>{tagged}</code>");
    }
    if bold {
        tagged = format!("<strong>{tagged}</strong>");
    }
    if italic {
        tagged = format!("<em>{tagged}</em>");
    }
    tagged
}

// ---------------------------------------------------------------------------
// 表格解析（上游 `write_strings_matrix`；XML 中末行是表头）
// ---------------------------------------------------------------------------

/// 解析表格原始 XML：返回行序列（每行单元格原文）；XML 末行作为表头。
fn parse_table_matrix(raw: &str) -> Vec<Vec<String>> {
    let mut reader = Reader::from_str(raw);
    reader.config_mut().trim_text(true);
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut current_row: Vec<String> = Vec::new();
    let mut in_row = false;
    let mut in_cell = false;
    let mut cell_text = String::new();

    while let Ok(event) = reader.read_event() {
        match event {
            Event::Start(element) => {
                let name = element.name();
                let name_str = name.as_ref().to_lowercase();
                if name_str == "row" {
                    in_row = true;
                    current_row = Vec::new();
                } else if in_row && name_str == "cell" {
                    in_cell = true;
                    cell_text.clear();
                }
            }
            Event::End(element) => {
                let name = element.name();
                let name_str = name.as_ref().to_lowercase();
                if in_cell && name_str == "cell" {
                    in_cell = false;
                    current_row.push(cell_text.trim().to_owned());
                } else if in_row && name_str == "row" {
                    in_row = false;
                    rows.push(std::mem::take(&mut current_row));
                }
            }
            Event::Text(text) if in_cell => {
                if let Ok(decoded) = quick_xml::escape::unescape(text.as_ref()) {
                    cell_text.push_str(decoded.as_ref());
                }
            }
            Event::Empty(element) => {
                let name = element.name();
                let name_str = name.as_ref().to_lowercase();
                if in_row && name_str == "cell" {
                    current_row.push(String::new());
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    rows
}

/// 渲染表格（spec §4.4）：XML 末行为表头 `<th>`，先渲染；其余行 `<td>` 保持原序；
/// 空单元格输出空格。
fn render_table(table: &Table) -> String {
    let mut rows = parse_table_matrix(&table.text);
    if rows.is_empty() {
        return "<table class=\"table\"></table>".to_owned();
    }
    let Some(header) = rows.pop() else {
        return "<table class=\"table\"></table>".to_owned();
    };
    let mut html = String::from("<table class=\"table\">");
    let render_row = |html: &mut String, row: &[String], header: bool| {
        html.push_str("<tr>");
        for cell in row {
            let mut content = xml_escape(cell);
            if content.is_empty() {
                content = " ".to_owned();
            }
            if header {
                html.push_str(&format!("<th>{content}</th>"));
            } else {
                html.push_str(&format!("<td>{content}</td>"));
            }
        }
        html.push_str("</tr>");
    };
    render_row(&mut html, &header, true);
    for row in &rows {
        render_row(&mut html, row, false);
    }
    html.push_str("</table>");
    html
}

/// 代码框 / 代码节点正文：文本转义，`\n` → `<br />`。
fn render_code_text(text: &str) -> String {
    let escaped = xml_escape(text);
    escaped.replace('\n', "<br />")
}

// ---------------------------------------------------------------------------
// 节点正文渲染
// ---------------------------------------------------------------------------

/// 资源规划结果：待落盘字节与归属。
struct PlannedResource {
    rel_path: String,
    bytes: Vec<u8>,
    owner: NodeId,
    kind: ResourceKind,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ResourceKind {
    Image,
    EmbeddedFile,
}

/// 规划单个节点的图片/内嵌文件资源（共享节点归属主节点）。
fn plan_node_resources(doc: &Document, id: NodeId, planned: &mut Vec<PlannedResource>) {
    let Some((master_id, entry)) = resolve_node(doc, id) else {
        return;
    };
    let mut image_n = 0usize;
    for anchor in &entry.content.anchors {
        match anchor {
            AnchoredObject::ImagePng(image) => {
                image_n += 1;
                let rel = format!("images/{}-{image_n}.png", master_id.raw());
                planned.push(PlannedResource {
                    rel_path: rel,
                    bytes: image.png.clone(),
                    owner: master_id,
                    kind: ResourceKind::Image,
                });
            }
            AnchoredObject::ImageLatex(_) => {
                image_n += 1;
                let rel = format!("images/{}-{image_n}.png", master_id.raw());
                planned.push(PlannedResource {
                    rel_path: rel,
                    bytes: ASSET_TEX_PLACEHOLDER.to_vec(),
                    owner: master_id,
                    kind: ResourceKind::Image,
                });
            }
            AnchoredObject::ImageEmbFile(file) => {
                let safe_name = sanitize_filename(&file.file_name);
                let rel = format!("EmbeddedFiles/{}-{safe_name}", master_id.raw());
                // 上游对同名内嵌文件按路径重复写盘（后者覆盖前者），不追加序号；
                // 清单按最终落盘文件去重，保留后写 blob。
                if let Some(existing) = planned
                    .iter_mut()
                    .find(|p| p.rel_path == rel && p.kind == ResourceKind::EmbeddedFile)
                {
                    existing.bytes = file.blob.clone();
                } else {
                    planned.push(PlannedResource {
                        rel_path: rel,
                        bytes: file.blob.clone(),
                        owner: master_id,
                        kind: ResourceKind::EmbeddedFile,
                    });
                }
            }
            _ => {}
        }
    }
}

/// 渲染节点正文中的锚定对象（不含外层 `<p>` 包裹）。
fn render_anchor(
    anchor: &AnchoredObject,
    master_id: NodeId,
    image_n: &mut usize,
    filename_map: &BTreeMap<NodeId, String>,
    single_file: bool,
) -> String {
    match anchor {
        AnchoredObject::ImageAnchor(image) => {
            format!("<a name=\"{}\"></a>", xml_escape(&image.anchor_name))
        }
        AnchoredObject::ImagePng(image) => {
            *image_n += 1;
            let rel = format!("images/{}-{image_n}.png", master_id.raw());
            let mut img = format!("<img src=\"{rel}\" alt=\"{rel}\" />");
            if !image.link.is_empty() {
                let href = resolve_href(&image.link, filename_map, single_file);
                if !href.is_empty() {
                    img = format!("<a href=\"{href}\">{img}</a>");
                }
            }
            img
        }
        AnchoredObject::ImageLatex(_) => {
            *image_n += 1;
            let rel = format!("images/{}-{image_n}.png", master_id.raw());
            format!("<img src=\"{rel}\" alt=\"{rel}\" />")
        }
        AnchoredObject::ImageEmbFile(file) => {
            let safe_name = sanitize_filename(&file.file_name);
            let rel = format!("EmbeddedFiles/{}-{safe_name}", master_id.raw());
            let align = align_style(file.justification);
            let label = xml_escape(&file.file_name);
            format!(
                "<table style=\"{align}\"><tr><td><a href=\"{rel}\">Linked file: {label} </a></td></tr></table>"
            )
        }
        AnchoredObject::TableHeavy(table) | AnchoredObject::TableLight(table) => {
            render_table(table)
        }
        AnchoredObject::CodeBox(boxed) => {
            format!(
                "<div class=\"codebox\"><pre>{}</pre></div>",
                render_code_text(&boxed.text)
            )
        }
        AnchoredObject::Link(_) => String::new(),
    }
}

/// 判断节点是否为纯文本/富文本节点（其余为代码型节点）。
fn is_text_node(entry: &NodeEntry) -> bool {
    entry.data.syntax == PLAIN_TEXT_SYNTAX || entry.data.syntax == RICH_TEXT_SYNTAX
}

/// 渲染节点正文（blocks + 锚定对象交错；spec §4.3/§4.4）。
fn render_node_body(
    doc: &Document,
    id: NodeId,
    filename_map: &BTreeMap<NodeId, String>,
    single_file: bool,
) -> String {
    let Some((master_id, entry)) = resolve_node(doc, id) else {
        return String::new();
    };
    if !is_text_node(entry) {
        // 代码型节点：整段 `<pre>`（语法高亮颜色见 spec §6.4 已知差异）。
        return format!(
            "<pre>{}</pre>",
            render_code_text(&entry.content.plain_text())
        );
    }

    let pieces = collect_pieces(&entry.content);
    let mut html = String::new();
    let mut cursor = 0usize;
    let mut image_n = 0usize;

    for anchor in &entry.content.anchors {
        let off = anchor.char_offset();
        // 落在 [cursor, off) 区间内的文本片段
        for piece in &pieces {
            if piece.end <= cursor {
                continue;
            }
            if piece.start >= off {
                break;
            }
            let lo = piece.start.max(cursor);
            let hi = piece.end.min(off);
            if hi > lo {
                let sub_start = lo - piece.start;
                let sub_text: String = piece.text.chars().skip(sub_start).take(hi - lo).collect();
                let href = piece
                    .style
                    .link
                    .as_deref()
                    .map(|raw| resolve_href(raw, filename_map, single_file))
                    .unwrap_or_default();
                html.push_str(&render_span(&sub_text, &piece.style, &href));
            }
        }
        let widget = render_anchor(anchor, master_id, &mut image_n, filename_map, single_file);
        html.push_str(&widget);
        cursor = off;
    }
    // 尾随文本
    for piece in &pieces {
        if piece.end <= cursor {
            continue;
        }
        let lo = piece.start.max(cursor);
        let sub_start = lo - piece.start;
        let sub_text: String = piece.text.chars().skip(sub_start).collect();
        let href = piece
            .style
            .link
            .as_deref()
            .map(|raw| resolve_href(raw, filename_map, single_file))
            .unwrap_or_default();
        html.push_str(&render_span(&sub_text, &piece.style, &href));
    }

    // 按上游口径：文本行逐个 `<p>`；末尾空行不输出（spec §4.3）。
    let lines: Vec<&str> = html.split('\n').collect();
    let mut body = String::new();
    let last_idx = lines.len().saturating_sub(1);
    for (i, line) in lines.iter().enumerate() {
        if i < last_idx || !line.is_empty() {
            body.push_str(&format!("<p>{line}</p>"));
        }
    }
    body
}

// ---------------------------------------------------------------------------
// 公开纯渲染函数
// ---------------------------------------------------------------------------

/// 纯渲染：把单节点内容渲染成节点页 `<div class='page'>…</div>` 内部片段。
///
/// `single_file` 控制锚点与链接重写（spec §1.4/§4.6）。共享节点渲染主节点内容。
pub fn render_node_page(
    document: &Document,
    node_id: NodeId,
    options: &HtmlExportOptions,
) -> String {
    let filename_map = build_filename_map(document, &selected_ids(document, options));
    let Some((master_id, entry)) = resolve_node(document, node_id) else {
        return String::new();
    };
    let filename = node_html_filename(&document.tree, node_id);
    let depth = node_depth(&document.tree, node_id);
    let body = render_node_body(document, node_id, &filename_map, options.single_file);

    let mut html = String::from("<div class='page'>");
    if options.single_file {
        html.push_str(&format!("<a name=\"{filename}\"></a>"));
        if options.include_node_name {
            html.push_str(&format!(
                "<h1 class='title level-{depth}'>{}</h1><br/>",
                xml_escape(&entry.data.name)
            ));
        }
    } else if options.include_node_name {
        html.push_str(&format!(
            "<h1 class='title'>{}</h1><br/>",
            xml_escape(&entry.data.name)
        ));
    }
    html.push_str(&body);
    if !options.single_file && !options.index_in_page {
        html.push_str("<p align=\"center\"><img src=\"images/home.svg\" height=\"22\" width=\"22\">  <a href=\"index.html\">Index</a></p>");
    }
    html.push_str("</div>");
    // master_id 仅用于资源归属，避免未使用告警（共享节点文件名按自身 id）。
    let _ = master_id;
    html
}

/// 纯渲染：目录模式 index 页双栏树导航（`<div class='two-panels'>…` 或 `<div class='page'>…`）。
pub fn render_index_page(
    document: &Document,
    options: &HtmlExportOptions,
    page_map: &[(NodeId, String)],
) -> String {
    let map: BTreeMap<NodeId, String> = page_map.iter().cloned().collect();
    let selected: BTreeSet<NodeId> = selected_ids(document, options).into_iter().collect();
    // 根层只放选中的根节点；子节点递归交给 `render_tree_node`（对齐上游
    // `ct_export2html.cc` 从 roots 起递归，不在顶层二次展开）。
    let roots: Vec<NodeId> = selected_root_ids(document, options)
        .into_iter()
        .filter(|id| selected.contains(id))
        .collect();
    let mut tree = String::from("<div class='tree'>\n");
    tree.push_str("<p>\n<strong>Index</strong></br>\n");
    tree.push_str("<button onclick='expandAllSubtrees()'>Expand All</button> <button onclick='collapseAllSubtrees()'>Collapse All</button>\n");
    tree.push_str("</p>\n<ul class='outermost'>\n");
    for root_id in roots {
        render_tree_node(document, root_id, &map, &selected, options, &mut tree);
    }
    tree.push_str("</ul>\n</div>\n");

    if options.index_in_page {
        format!(
            "<div class='two-panels'>\n<div class='tree-panel'>\n{tree}</div>\n<div class='page-panel'><iframe src='' id='page_frame'></iframe></div></div>"
        )
    } else {
        format!("<div class='page'>{tree}</div>")
    }
}

/// 递归生成树导航条目（spec §2.5）；子节点只取选中集合内的节点（对齐上游选中层级）。
fn render_tree_node(
    doc: &Document,
    id: NodeId,
    map: &BTreeMap<NodeId, String>,
    selected: &BTreeSet<NodeId>,
    options: &HtmlExportOptions,
    out: &mut String,
) {
    let Some(entry) = doc.node(id) else { return };
    let href = map.get(&id).cloned().unwrap_or_default();
    // onclick 上下文中文件名里的单引号需要转义（上游 `str::replace(href, "'", "\\'")`）。
    let js_href = href.replace('\'', "\\'");
    let name = xml_escape(&entry.data.name);
    let children: Vec<NodeId> = match doc.tree.children_of(id) {
        Ok(children) => children
            .iter()
            .copied()
            .filter(|c| selected.contains(c))
            .collect(),
        Err(_) => Vec::new(),
    };
    let has_children = !children.is_empty();

    if !has_children {
        if options.index_in_page {
            out.push_str(&format!(
                "<li class='leaf'><a href='#' onclick=\"changeFrame('{js_href}')\">{name}</a></li>\n"
            ));
        } else {
            out.push_str(&format!(
                "<li class='leaf'><a href='{href}'>{name}</a></li>\n"
            ));
        }
    } else if options.index_in_page {
        // 上游 `<li>…</li>` 与 `<ul class='subtree'>` 同行拼接，不在中间插换行。
        out.push_str(&format!(
            "<li><button onclick='toggleSubTree(this)'>-</button> <a href='#' onclick=\"changeFrame('{js_href}')\">{name}</a></li><ul class='subtree'>\n"
        ));
        for child in children {
            render_tree_node(doc, child, map, selected, options, out);
        }
        out.push_str("</ul>\n");
    } else {
        out.push_str(&format!("<li><button onclick='toggleSubTree(this)'>-</button> <a href='{href}'>{name}</a></li><ul class='subtree'>\n"));
        for child in children {
            render_tree_node(doc, child, map, selected, options, out);
        }
        out.push_str("</ul>\n");
    }
}

// ---------------------------------------------------------------------------
// 节点选择与文件名表
// ---------------------------------------------------------------------------

/// 根层节点：`options.roots` 或文档根的直接子节点（不在此递归展开整棵 preorder）。
fn selected_root_ids(doc: &Document, options: &HtmlExportOptions) -> Vec<NodeId> {
    match &options.roots {
        Some(roots) => roots
            .iter()
            .copied()
            .filter(|r| doc.tree.contains(*r))
            .collect(),
        None => match doc.tree.children_of(NodeId::ROOT) {
            Ok(children) => children.to_vec(),
            Err(_) => Vec::new(),
        },
    }
}

/// 按选项确定要导出的节点 id 序列（preorder 或 roots + 子树）。
fn selected_ids(doc: &Document, options: &HtmlExportOptions) -> Vec<NodeId> {
    match &options.roots {
        None => doc.tree.preorder(),
        Some(roots) => {
            let mut out = Vec::new();
            let mut seen = BTreeSet::new();
            for root in roots {
                if !doc.tree.contains(*root) {
                    continue;
                }
                push_subtree(doc, *root, options.include_subnodes, &mut out, &mut seen);
            }
            out
        }
    }
}

fn push_subtree(
    doc: &Document,
    id: NodeId,
    include_subnodes: bool,
    out: &mut Vec<NodeId>,
    seen: &mut BTreeSet<NodeId>,
) {
    if !seen.insert(id) {
        return;
    }
    out.push(id);
    if !include_subnodes {
        return;
    }
    if let Ok(children) = doc.tree.children_of(id) {
        for child in children.iter() {
            push_subtree(doc, *child, true, out, seen);
        }
    }
}

/// 构建节点 id → HTML 文件名表（链接重写用）。
fn build_filename_map(doc: &Document, ids: &[NodeId]) -> BTreeMap<NodeId, String> {
    let mut map = BTreeMap::new();
    for id in ids {
        map.insert(*id, node_html_filename(&doc.tree, *id));
    }
    map
}

// ---------------------------------------------------------------------------
// IO 落盘（spec §2 / §3）
// ---------------------------------------------------------------------------

/// 导出 HTML 到 `out_dir`（父目录）。实际落盘根目录为 `out_dir/<basename>_HTML/`。
pub fn export_html_dir(
    document: &Document,
    out_dir: impl AsRef<Path>,
    options: &HtmlExportOptions,
) -> Result<HtmlExportReport, HtmlExportError> {
    validate_options(document, options)?;

    let out_dir = out_dir.as_ref();
    ensure_parent_dir(out_dir)?;

    let base_clean = sanitize_filename(&options.document_basename);
    let root = prepare_output_root(out_dir, &base_clean, options.overwrite)?;

    let ids = selected_ids(document, options);
    let filename_map = build_filename_map(document, &ids);

    // 规划资源（图片 / 内嵌文件）；共享节点资源归属主节点，不重复落盘。
    let mut planned: Vec<PlannedResource> = Vec::new();
    for id in &ids {
        let is_shared = document
            .node(*id)
            .and_then(|entry| entry.shared_master_id)
            .is_some();
        if !is_shared {
            plan_node_resources(document, *id, &mut planned);
        }
    }

    // 静态资源：res/ 两文件恒落盘；home.svg 仅目录模式。
    std::fs::create_dir_all(root.join("res"))?;
    write_resource(&root, "res/styles4.css", ASSET_STYLES)?;
    write_resource(&root, "res/script3.js", ASSET_SCRIPT)?;
    if !options.single_file {
        std::fs::create_dir_all(root.join("images"))?;
        write_resource(&root, "images/home.svg", ASSET_HOME)?;
    }

    // 规划资源落盘（按需建 images/EmbeddedFiles）。
    let mut images: Vec<(NodeId, String)> = Vec::new();
    let mut embedded: Vec<(NodeId, String)> = Vec::new();
    for res in &planned {
        let dir = root.join(Path::new(&res.rel_path).parent().unwrap_or(Path::new("")));
        std::fs::create_dir_all(dir)?;
        write_resource(&root, &res.rel_path, &res.bytes)?;
        match res.kind {
            ResourceKind::Image => images.push((res.owner, res.rel_path.clone())),
            ResourceKind::EmbeddedFile => embedded.push((res.owner, res.rel_path.clone())),
        }
    }

    let mut files: Vec<ExportedFile> = Vec::new();
    let mut node_pages: Vec<(NodeId, String)> = Vec::new();

    if options.single_file {
        // 单文件：index.html 内联全部节点。
        let mut index = HTML_HEADER.replace("{title}", &xml_escape(&options.document_basename));
        for id in &ids {
            index.push_str(&render_node_page(document, *id, options));
        }
        index.push_str(HTML_FOOTER);
        write_resource(&root, "index.html", index.as_bytes())?;
        files.push(ExportedFile {
            rel_path: "index.html".to_owned(),
            size: index.len() as u64,
            sha256: sha256_hex(index.as_bytes()),
        });
        // spec §3.2：node_pages 记录锚点名（= html 文件名），不带 `index.html#` 前缀。
        for id in &ids {
            let filename = filename_map.get(id).cloned().unwrap_or_default();
            node_pages.push((*id, filename));
        }
    } else {
        // 目录模式：index.html + 每节点一页。
        let page_map: Vec<(NodeId, String)> =
            filename_map.iter().map(|(k, v)| (*k, v.clone())).collect();
        let index_tree = render_index_page(document, options, &page_map);
        let mut index = HTML_HEADER.replace("{title}", &xml_escape(&options.document_basename));
        index.push_str(&index_tree);
        index.push_str("<script src='res/script3.js'></script>\n");
        index.push_str(HTML_FOOTER);
        write_resource(&root, "index.html", index.as_bytes())?;
        files.push(ExportedFile {
            rel_path: "index.html".to_owned(),
            size: index.len() as u64,
            sha256: sha256_hex(index.as_bytes()),
        });

        for id in &ids {
            let page = render_node_page(document, *id, options);
            let filename = filename_map.get(id).cloned().unwrap_or_default();
            let page_html = HTML_HEADER.replace(
                "{title}",
                &xml_escape(
                    document
                        .node(*id)
                        .map(|e| e.data.name.as_str())
                        .unwrap_or(""),
                ),
            );
            let mut page_full = page_html;
            page_full.push_str(&page);
            page_full.push_str(HTML_FOOTER);
            write_resource(&root, &filename, page_full.as_bytes())?;
            files.push(ExportedFile {
                rel_path: filename.clone(),
                size: page_full.len() as u64,
                sha256: sha256_hex(page_full.as_bytes()),
            });
            node_pages.push((*id, filename));
        }
    }

    // 规划资源补登到 files 清单。
    for res in &planned {
        let rel = Path::new(&res.rel_path);
        let on_disk = root.join(rel);
        let bytes = std::fs::read(&on_disk)?;
        files.push(ExportedFile {
            rel_path: res.rel_path.clone(),
            size: bytes.len() as u64,
            sha256: sha256_hex(&bytes),
        });
    }
    files.push(ExportedFile {
        rel_path: "res/styles4.css".to_owned(),
        size: ASSET_STYLES.len() as u64,
        sha256: sha256_hex(ASSET_STYLES),
    });
    files.push(ExportedFile {
        rel_path: "res/script3.js".to_owned(),
        size: ASSET_SCRIPT.len() as u64,
        sha256: sha256_hex(ASSET_SCRIPT),
    });
    if !options.single_file {
        files.push(ExportedFile {
            rel_path: "images/home.svg".to_owned(),
            size: ASSET_HOME.len() as u64,
            sha256: sha256_hex(ASSET_HOME),
        });
    }

    files.sort_by(|a, b| a.rel_path.cmp(&b.rel_path));
    images.sort_by(|a, b| a.1.cmp(&b.1));
    embedded.sort_by(|a, b| a.1.cmp(&b.1));

    Ok(HtmlExportReport {
        files,
        node_pages,
        images,
        embedded_files: embedded,
    })
}

/// 选项校验：basename 非空且不含路径分隔符；roots 全部存在。
fn validate_options(doc: &Document, options: &HtmlExportOptions) -> Result<(), HtmlExportError> {
    if options.document_basename.is_empty() {
        return Err(HtmlExportError::InvalidOptions(
            "document_basename must not be empty".to_owned(),
        ));
    }
    if options.document_basename.contains('/') || options.document_basename.contains('\\') {
        return Err(HtmlExportError::InvalidOptions(
            "document_basename must not contain path separators".to_owned(),
        ));
    }
    if let Some(roots) = &options.roots {
        for id in roots {
            if !doc.tree.contains(*id) {
                return Err(HtmlExportError::InvalidOptions(format!(
                    "root node {id} not found in document"
                )));
            }
        }
    }
    Ok(())
}

/// 逐级创建 `out_dir`；若某已存在的分量不是目录 → InvalidOutputPath。
fn ensure_parent_dir(out_dir: &Path) -> Result<(), HtmlExportError> {
    let mut current = out_dir.parent();
    while let Some(dir) = current {
        if dir.exists() && !dir.is_dir() {
            return Err(HtmlExportError::InvalidOutputPath(format!(
                "{} is not a directory",
                dir.display()
            )));
        }
        current = dir.parent();
    }
    Ok(())
}

/// 准备落盘根目录（spec §2.3）：overwrite 清空重建；否则递增 `_HTML002/003…` 后缀。
fn prepare_output_root(
    out_dir: &Path,
    base_clean: &str,
    overwrite: bool,
) -> Result<PathBuf, HtmlExportError> {
    std::fs::create_dir_all(out_dir)?;
    let base = format!("{base_clean}_HTML");
    let mut root = out_dir.join(&base);
    if overwrite {
        if root.exists() {
            std::fs::remove_dir_all(&root)?;
        }
        std::fs::create_dir_all(&root)?;
        return Ok(root);
    }
    let mut suffix = 2u32;
    while root.exists() {
        root = out_dir.join(format!("{base}{suffix:03}"));
        suffix += 1;
    }
    std::fs::create_dir_all(&root)?;
    Ok(root)
}

/// 允许的资源一级目录：根层 HTML、`res/`、`images/`、`EmbeddedFiles/`。
fn allowed_resource_prefix(rel_path: &str) -> bool {
    let mut parts = rel_path.split('/');
    match parts.next() {
        None | Some("") => false,
        Some("res") | Some("images") | Some("EmbeddedFiles") => true,
        Some(first) => !rel_path.contains('/') && !first.starts_with('.'),
    }
}

/// 写出一个资源文件并做路径穿越与前缀校验（spec §6.2）。
fn write_resource(root: &Path, rel_path: &str, bytes: &[u8]) -> Result<(), HtmlExportError> {
    let rel = Path::new(rel_path);
    let has_parent_dir = rel
        .components()
        .any(|c| matches!(c, std::path::Component::ParentDir));
    if has_parent_dir || !allowed_resource_prefix(rel_path) {
        return Err(HtmlExportError::InvalidOutputPath(format!(
            "resource path escapes root: {rel_path}"
        )));
    }
    let target = root.join(rel);
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(&target, bytes)?;
    Ok(())
}

// ---------------------------------------------------------------------------
// 测试（spec §5 矩阵；纯渲染单测不碰磁盘，IO 用例落 tempdir）
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use ct_core::{
        AnchoredObject, Block, EmbeddedFile, Justification, NodeContent, NodeData, TextSpan,
    };
    use ct_storage::crypt::load_encrypted;
    use ct_storage::ctb::load_ctb;
    use ct_storage::ctd::load_ctd;
    use ct_storage::multifile::load_multifile;
    use tempfile::tempdir;

    const TEST_PASSWORD: &str = "7zr";

    fn fixtures_dir() -> PathBuf {
        let manifest = std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR");
        PathBuf::from(manifest).join("../ct-testkit/fixtures")
    }

    fn load_fixture(name: &str) -> Document {
        let path = fixtures_dir().join(name);
        match path.extension().and_then(|e| e.to_str()) {
            Some("ctb") => load_ctb(&path).expect("ctb loads").document,
            Some("ctd") => load_ctd(&path).expect("ctd loads").document,
            Some("ctx") | Some("ctz") => {
                load_encrypted(&path, TEST_PASSWORD)
                    .expect("encrypted loads")
                    .document
            }
            _ => load_multifile(&path).expect("multifile loads").document,
        }
    }

    fn opts(basename: &str, single_file: bool) -> HtmlExportOptions {
        HtmlExportOptions {
            document_basename: basename.to_owned(),
            single_file,
            ..HtmlExportOptions::default()
        }
    }

    /// §5.3 静态资源字节基线（SHA-256 + 字节数）。
    #[test]
    fn embedded_assets_match_baseline() {
        assert_eq!(ASSET_STYLES.len(), 4654);
        assert_eq!(
            sha256_hex(ASSET_STYLES),
            "c51b7d57261816132e6007a98050a60c6cb60cdc6ffb59f426a90d13e2720fb4"
        );
        assert_eq!(ASSET_SCRIPT.len(), 2533);
        assert_eq!(
            sha256_hex(ASSET_SCRIPT),
            "b4e14caaff39b79f28aa67758fbfe9777d6ce07a9b19ad0f59cd8366f2086ad3"
        );
        assert_eq!(ASSET_HOME.len(), 6322);
        assert_eq!(
            sha256_hex(ASSET_HOME),
            "ceb9b82d09a042780f3ae9423b80c470b57773eb545c8efc50f8a38df4b7a905"
        );
    }

    #[test]
    fn sanitize_filename_rules() {
        assert_eq!(sanitize_filename("a/b\\c"), "a-b-c");
        assert_eq!(sanitize_filename("x*y:z?q<a>b|c"), "xyzqabc");
        assert_eq!(sanitize_filename("spa ce"), "spa_ce");
        assert_eq!(sanitize_filename("x#y"), "x~y");
        assert_eq!(sanitize_filename("  trim me  "), "trim_me");
        assert_eq!(
            sanitize_filename("ünicode-名(名).txt"),
            "ünicode-名(名).txt"
        );
    }

    fn synthetic_doc() -> Document {
        let mut doc = Document::new();
        let mut root_data = NodeData::new("Root");
        root_data.syntax = RICH_TEXT_SYNTAX.to_owned();
        let root = doc
            .create_node(
                NodeId::ROOT,
                root_data,
                NodeContent::from_plain_text("hello <b> & \"x\""),
            )
            .expect("root node");
        let mut child_data = NodeData::new("子 节点");
        child_data.syntax = PLAIN_TEXT_SYNTAX.to_owned();
        doc.create_node(
            root,
            child_data,
            NodeContent::from_plain_text("line1\nline2"),
        )
        .expect("child node");
        doc
    }

    #[test]
    fn synthetic_dir_mode_layout_and_report() {
        let doc = synthetic_doc();
        let dir = tempdir().unwrap();
        let report = export_html_dir(&doc, dir.path(), &opts("synthetic.ctd", false)).unwrap();

        let rel: Vec<String> = report.files.iter().map(|f| f.rel_path.clone()).collect();
        // index + 2 节点页 + 2 静态资源 + home.svg
        assert_eq!(rel.len(), 6, "files: {rel:?}");
        assert!(rel.contains(&"index.html".to_owned()));
        assert!(rel.contains(&"res/styles4.css".to_owned()));
        assert!(rel.contains(&"res/script3.js".to_owned()));
        assert!(rel.contains(&"images/home.svg".to_owned()));
        assert_eq!(report.node_pages.len(), 2);

        let index =
            std::fs::read_to_string(dir.path().join("synthetic.ctd_HTML/index.html")).unwrap();
        assert!(index.contains("<div class='two-panels'>"));
        assert!(index.contains("id='page_frame'"));
        assert!(index.contains("<script src='res/script3.js'></script>"));
        assert!(index.contains("changeFrame("));
        // 节点页文件
        for (_, rel) in &report.node_pages {
            assert!(std::fs::metadata(dir.path().join("synthetic.ctd_HTML").join(rel)).is_ok());
        }
        // 静态资源字节与内嵌基线一致
        let styles = std::fs::read(dir.path().join("synthetic.ctd_HTML/res/styles4.css")).unwrap();
        assert_eq!(sha256_hex(&styles), sha256_hex(ASSET_STYLES));
    }

    #[test]
    fn synthetic_single_file_no_home_no_iframe() {
        let doc = synthetic_doc();
        let dir = tempdir().unwrap();
        let report = export_html_dir(&doc, dir.path(), &opts("synthetic.ctd", true)).unwrap();

        let rel: Vec<String> = report.files.iter().map(|f| f.rel_path.clone()).collect();
        // index + 2 静态资源（无 home.svg、无独立节点页）
        assert_eq!(rel.len(), 3, "files: {rel:?}");
        assert!(!rel.contains(&"images/home.svg".to_owned()));

        let index =
            std::fs::read_to_string(dir.path().join("synthetic.ctd_HTML/index.html")).unwrap();
        assert!(!index.contains("two-panels"));
        assert!(!index.contains("page_frame"));
        assert!(!index.contains("script3.js"));
        // 两个节点片段都内联
        assert!(index.contains("<div class='page'>"));
        assert!(index.contains("hello &lt;b&gt; &amp; &quot;x&quot;"));
        assert!(index.contains("line1"));
        assert!(index.contains("line2"));
    }

    #[test]
    fn reproducible_two_runs_identical() {
        let doc = synthetic_doc();
        let a = tempdir().unwrap();
        let b = tempdir().unwrap();
        let r1 = export_html_dir(&doc, a.path(), &opts("rep.ctd", false)).unwrap();
        let r2 = export_html_dir(&doc, b.path(), &opts("rep.ctd", false)).unwrap();
        let mut s1: Vec<(String, String)> = r1
            .files
            .iter()
            .map(|f| (f.rel_path.clone(), f.sha256.clone()))
            .collect();
        let mut s2: Vec<(String, String)> = r2
            .files
            .iter()
            .map(|f| (f.rel_path.clone(), f.sha256.clone()))
            .collect();
        s1.sort();
        s2.sort();
        assert_eq!(s1, s2);
    }

    #[test]
    fn invalid_basename_rejected() {
        let doc = synthetic_doc();
        let dir = tempdir().unwrap();
        let bad = HtmlExportOptions {
            document_basename: "bad/name.ctd".to_owned(),
            ..HtmlExportOptions::default()
        };
        assert!(matches!(
            export_html_dir(&doc, dir.path(), &bad),
            Err(HtmlExportError::InvalidOptions(_))
        ));
    }

    #[test]
    fn missing_root_rejected() {
        let doc = synthetic_doc();
        let dir = tempdir().unwrap();
        let bad = HtmlExportOptions {
            roots: Some(vec![NodeId::new(99999)]),
            document_basename: "x.ctd".to_owned(),
            ..HtmlExportOptions::default()
        };
        assert!(matches!(
            export_html_dir(&doc, dir.path(), &bad),
            Err(HtmlExportError::InvalidOptions(_))
        ));
    }

    #[test]
    fn output_parent_is_plain_file_rejected() {
        let doc = synthetic_doc();
        let dir = tempdir().unwrap();
        let file = dir.path().join("not-a-dir");
        std::fs::write(&file, "x").unwrap();
        let bad = HtmlExportOptions {
            document_basename: "x.ctd".to_owned(),
            ..HtmlExportOptions::default()
        };
        assert!(matches!(
            export_html_dir(&doc, file.join("sub"), &bad),
            Err(HtmlExportError::InvalidOutputPath(_))
        ));
    }

    #[test]
    fn overwrite_and_suffix() {
        let doc = synthetic_doc();
        let dir = tempdir().unwrap();
        let first = export_html_dir(&doc, dir.path(), &opts("dup.ctd", false)).unwrap();
        let root1 = dir.path().join("dup.ctd_HTML");
        assert!(root1.is_dir());
        // 不覆盖：第二次落到 dup.ctd_HTML002
        let second = export_html_dir(&doc, dir.path(), &opts("dup.ctd", false)).unwrap();
        assert!(dir.path().join("dup.ctd_HTML002").is_dir());
        assert_ne!(first.files.len(), 0);
        assert_eq!(second.files.len(), first.files.len());
        // overwrite=true：清空原根重建，不新增后缀目录
        let overwrite = HtmlExportOptions {
            overwrite: true,
            ..opts("dup.ctd", false)
        };
        let third = export_html_dir(&doc, dir.path(), &overwrite).unwrap();
        assert!(root1.is_dir());
        assert_eq!(third.files.len(), first.files.len());
    }

    /// §5.3 矩阵文件数冒烟：目录/单文件清单数对齐。
    #[test]
    fn fixture_matrix_file_counts() {
        let cases: &[(&str, bool, usize)] = &[
            ("test_документ.ctb", false, 17),
            ("test_документ.ctb", true, 6),
            ("test_документ.ctd", false, 17),
            ("test_документ.ctd", true, 6),
            ("test_документ.ctx", false, 17),
            ("test_документ.ctz", false, 17),
            ("test_папка", false, 17),
            ("test_папка", true, 6),
            ("mimetype_ctb.ctb", false, 11),
            ("MULTI_NODE_TEST_FIXTURE.ctd", false, 51),
            ("MULTI_NODE_TEST_FIXTURE.ctd", true, 4),
            ("7zr.ctz", false, 5),
            ("test_pdf_unicode_link.ctd", false, 5),
            ("test_pdf_unicode_link.ctd", true, 3),
        ];
        for (name, single, expected) in cases {
            let doc = load_fixture(name);
            let dir = tempdir().unwrap();
            let report = export_html_dir(&doc, dir.path(), &opts(name, *single))
                .unwrap_or_else(|e| panic!("{name} export failed: {e}"));
            assert_eq!(
                report.files.len(),
                *expected,
                "fixture {name} single={single}"
            );
        }
    }

    /// 真实 fixtures：关键片段、资源归属、链接重写对齐真值。
    #[test]
    fn real_fixture_single_fragments_and_resources() {
        let doc = load_fixture("test_документ.ctb");
        let dir = tempdir().unwrap();
        let report = export_html_dir(&doc, dir.path(), &opts("test_документ.ctb", true)).unwrap();
        let index =
            std::fs::read_to_string(dir.path().join("test_документ.ctb_HTML/index.html")).unwrap();

        // 富文本 span 映射（truth 对齐）
        assert!(index.contains("<span style=\"color:#ff0000;\">fore</span>"));
        assert!(index.contains("<span style=\"background-color:#e6e6fa;\">back</span>"));
        assert!(index.contains("<strong>bold</strong>"));
        assert!(index.contains("<em>italic</em>"));
        assert!(index.contains("<span style=\"text-decoration:underline;\">under</span>"));
        assert!(index.contains("<h1>h1</h1>"));
        assert!(index.contains("<small>small</small>"));
        assert!(index.contains("<sup><span style=\"indent:1;\">super</span></sup>"));
        assert!(index.contains("<code>mono</code>"));

        // 表格：表头在前
        assert!(
            index.contains("<tr><th>h1</th><th>h2</th></tr><tr><td>йцукенгшщз</td><td>2</td></tr>")
        );
        // 锚点 / 图片 / 内嵌文件 / 链接重写
        assert!(index.contains("<a name=\"йцукенгшщз\"></a>"));
        assert!(index.contains("<img src=\"images/5-1.png\" alt=\"images/5-1.png\" />"));
        assert!(index.contains("<img src=\"images/5-2.png\" alt=\"images/5-2.png\" />"));
        assert!(index.contains("EmbeddedFiles/5-йцукенгшщз.txt"));
        assert!(index.contains("link to node ‘d’"));
        assert!(index.contains("<a href=\"#d_4.html\">"));
        assert!(index.contains("<a href=\"#йцукенгшщз\">"));
        assert!(index.contains("<a href=\"file:///etc\">"));
        assert!(index.contains("<a href=\"file:///etc/fstab\">"));

        // 资源清单归属主节点 5
        let images: Vec<&str> = report.images.iter().map(|(_, p)| p.as_str()).collect();
        assert!(images.contains(&"images/5-1.png"));
        assert!(images.contains(&"images/5-2.png"));
        assert_eq!(report.embedded_files.len(), 1);
        // 单文件不复制 home.svg
        assert!(!report.files.iter().any(|f| f.rel_path == "images/home.svg"));
    }

    #[test]
    fn plain_render_functions_are_pure() {
        let doc = synthetic_doc();
        let opts = HtmlExportOptions::default();
        let a = render_node_page(&doc, doc.tree.preorder()[0], &opts);
        let b = render_node_page(&doc, doc.tree.preorder()[0], &opts);
        assert_eq!(a, b);
        let tree = render_index_page(&doc, &opts, &report_map(&doc));
        assert!(tree.contains("<ul class='outermost'>"));
    }

    fn report_map(doc: &Document) -> Vec<(NodeId, String)> {
        let ids = doc.tree.preorder();
        ids.iter()
            .map(|id| (*id, node_html_filename(&doc.tree, *id)))
            .collect()
    }

    #[test]
    fn error_is_clone_send_sync_static() {
        fn assert_bound<T: Clone + Send + Sync + 'static>() {}
        assert_bound::<HtmlExportError>();
    }

    #[test]
    fn node_name_with_html_is_escaped() {
        let mut doc = Document::new();
        let mut data = NodeData::new("<b>x</b>");
        data.syntax = PLAIN_TEXT_SYNTAX.to_owned();
        let id = doc
            .create_node(NodeId::ROOT, data, NodeContent::from_plain_text("body"))
            .expect("node");
        let page = render_node_page(&doc, id, &HtmlExportOptions::default());
        assert!(page.contains("&lt;b&gt;x&lt;/b&gt;"));
    }

    /// 从 index 树 HTML 中提取节点文件名（`onclick` 与 `<a href>` 两种口径；
    /// 排除 iframe 占位 `href='#'`）。
    fn tree_hrefs(html: &str) -> Vec<String> {
        let mut out = Vec::new();
        for marker in ["changeFrame('", "<a href='"] {
            let mut start = 0usize;
            while let Some(pos) = html[start..].find(marker) {
                let at = start + pos + marker.len();
                let Some(rel) = html[at..].find('\'') else {
                    break;
                };
                let href = html[at..at + rel].to_owned();
                if href != "#" {
                    out.push(href);
                }
                start = at + rel;
            }
        }
        out
    }

    /// 统计 `<li>`/`<li class=...>` 条目数（不误匹配 `<link>`）。
    fn tree_li_count(html: &str) -> usize {
        html.matches("<li ").count() + html.matches("<li>").count()
    }

    #[test]
    fn index_tree_lists_each_node_once_with_unique_hrefs() {
        let doc = load_fixture("test_документ.ctb");
        let dir = tempdir().unwrap();
        let report = export_html_dir(&doc, dir.path(), &opts("tree.ctb", false)).unwrap();

        let index = std::fs::read_to_string(dir.path().join("tree.ctb_HTML/index.html")).unwrap();
        let li_count = tree_li_count(&index);
        let hrefs = tree_hrefs(&index);
        let unique: BTreeSet<&String> = hrefs.iter().collect();

        // 每个导出节点在导航树中只出现一次；href 不得重复。
        assert_eq!(li_count, report.node_pages.len());
        assert_eq!(hrefs.len(), report.node_pages.len());
        assert_eq!(unique.len(), report.node_pages.len());
        // 树内 href 与报告节点页文件名一一对应。
        let report_hrefs: BTreeSet<&String> = report.node_pages.iter().map(|(_, h)| h).collect();
        assert_eq!(unique, report_hrefs);
    }

    #[test]
    fn multi_tree_lists_each_node_once_with_unique_hrefs() {
        let doc = load_fixture("MULTI_NODE_TEST_FIXTURE.ctd");
        let dir = tempdir().unwrap();
        let report = export_html_dir(&doc, dir.path(), &opts("multi.ctd", false)).unwrap();
        let index = std::fs::read_to_string(dir.path().join("multi.ctd_HTML/index.html")).unwrap();
        let li_count = tree_li_count(&index);
        let hrefs = tree_hrefs(&index);
        let unique: BTreeSet<&String> = hrefs.iter().collect();
        assert_eq!(li_count, report.node_pages.len());
        assert_eq!(hrefs.len(), report.node_pages.len());
        assert_eq!(unique.len(), report.node_pages.len());
    }

    #[test]
    fn single_file_node_pages_record_filename_only() {
        let doc = synthetic_doc();
        let dir = tempdir().unwrap();
        let report = export_html_dir(&doc, dir.path(), &opts("single.ctd", true)).unwrap();
        assert!(!report.node_pages.is_empty());
        for (_, filename) in &report.node_pages {
            assert!(filename.ends_with(".html"), "filename: {filename}");
            assert!(!filename.contains('#'), "filename: {filename}");
            assert!(!filename.contains("index.html"), "filename: {filename}");
        }
    }

    #[test]
    fn utf16_units_count_bmp_and_supplementary() {
        assert_eq!(utf16_units('a'), 1);
        assert_eq!(utf16_units('中'), 1);
        assert_eq!(utf16_units('😀'), 2);
        assert_eq!(utf16_len("a😀"), 3);
        // 尾部保留：BMP 场景按字符数截断；补充平面字符整体保留，不拆代理对。
        assert_eq!(truncate_tail("abcdef", 4), "cdef");
        // 上限 2 时表情（2 码元）整块放不下，只保留尾部 BMP 字符 `y`。
        let truncated = truncate_tail("x😀y", 2);
        assert_eq!(truncated, "y");
        // 上限 3 时表情整块保留：`😀`(2) + `y`(1)。
        assert_eq!(truncate_tail("x😀y", 3), "😀y");
        assert_eq!(utf16_len("😀y"), 3);
    }

    #[test]
    fn embedded_same_name_overwrites_to_single_disk_file() {
        let mut doc = Document::new();
        let anchors = vec![
            AnchoredObject::ImageEmbFile(EmbeddedFile {
                char_offset: 0,
                justification: Justification::Left,
                file_name: "dup.txt".to_owned(),
                blob: b"first".to_vec(),
                time: 0,
            }),
            AnchoredObject::ImageEmbFile(EmbeddedFile {
                char_offset: 0,
                justification: Justification::Left,
                file_name: "dup.txt".to_owned(),
                blob: b"second".to_vec(),
                time: 0,
            }),
        ];
        let blocks = vec![Block::new(None, vec![TextSpan::plain("x")])];
        let content = NodeContent::from_parts(blocks, anchors);
        let mut data = NodeData::new("emb");
        data.syntax = RICH_TEXT_SYNTAX.to_owned();
        doc.create_node(NodeId::ROOT, data, content).expect("node");

        let dir = tempdir().unwrap();
        let report = export_html_dir(&doc, dir.path(), &opts("emb.ctb", false)).unwrap();

        // 上游同名内嵌文件重复写盘、后者覆盖；清单按最终落盘文件去重。
        assert_eq!(report.embedded_files.len(), 1);
        let rel = &report.embedded_files[0].1;
        assert!(rel.starts_with("EmbeddedFiles/"));
        let bytes = std::fs::read(dir.path().join("emb.ctb_HTML").join(rel)).unwrap();
        assert_eq!(bytes, b"second");
    }
}

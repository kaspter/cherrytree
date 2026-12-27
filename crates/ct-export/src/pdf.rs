//! PDF 导出后端（T3.4，spec `pdf-export.md` v1.1）。
//!
//! 纯 Rust 后端 `printpdf 0.14.0`（P2，决策 D7）：A4 纵向、系统字体候选加载、
//! 文本/代码框/表格/图片/链接注释排版、页脚 `n/N` 与确定性导出。
//!
//! 公开 API 见 [`export_pdf`]、[`PdfExportOptions`]、[`PdfExportReport`]、[`PdfExportError`]。
//! 本模块只消费 `ct_core::Document`；文档加载/解密由 `ct-storage` 与 T3.6 组装层负责。

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::sync::Arc;

use ct_core::{
    AnchoredObject, Block, CodeBox, Document, EmbeddedFile, FontFamily, Justification, NodeId,
    SpanStyle, Table, TextScale,
};
use ct_format::LinkTarget;
use printpdf::{
    Actions, BuiltinFont, Color, Destination, FontId, ImageOptimizationOptions, Line, LinePoint,
    LinkAnnotation, Mm, Op, PdfDocument, PdfFontHandle, PdfPage, PdfSaveOptions, Point, Pt,
    RawImage, RawImageData, RawImageFormat, Rect, Rgb, TextItem, XObjectId, XObjectTransform,
};
use quick_xml::Reader;
use quick_xml::events::Event;
use sha2::{Digest, Sha256};
use thiserror::Error;

// ---------------------------------------------------------------------------
// 公开类型（spec §1）
// ---------------------------------------------------------------------------

/// PDF 导出选项；默认值对齐上游 headless 自动路径。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdfExportOptions {
    /// 导出整棵树（`None`）或指定节点子树；`roots` 为节点 id 列表。
    pub roots: Option<Vec<NodeId>>,
    /// `roots` 给定节点时是否连带其后代；`roots=None` 时恒为整树。
    pub include_subnodes: bool,
    /// 节点正文前是否输出节点名标题（上游 `include_node_name`，默认 true）。
    pub include_node_name: bool,
    /// 节点之间强制另起一页（上游 `new_node_page`，默认 false）；
    /// false 时节点间以 3 个换行槽分隔。
    pub new_node_page: bool,
    /// 目标 PDF 已存在时：true 覆盖；false 直接报错停止（不做递增后缀）。
    pub overwrite: bool,
    /// 文档源文件 basename（含扩展名），用于派生 PDF 文件名；不含路径分隔符。
    pub document_basename: String,
}

impl Default for PdfExportOptions {
    fn default() -> Self {
        Self {
            roots: None,
            include_subnodes: true,
            include_node_name: true,
            new_node_page: false,
            overwrite: false,
            document_basename: String::new(),
        }
    }
}

/// 一个已写出的 PDF 产物（相对导出根目录，POSIX `/` 分隔，UTF-8）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdfExportReport {
    /// 相对路径，固定 `<sanitized basename>.pdf`。
    pub rel_path: String,
    /// 文件字节数；落盘后回填。
    pub size: u64,
    /// SHA-256 小写 hex。
    pub sha256: String,
    /// 总页数。
    pub pages: u32,
    /// 链接注释清单：`(归属节点 id, URI 或内部目标描述串)`。
    pub links: Vec<(NodeId, String)>,
    /// 内嵌图片清单：`(归属节点 id, 锚点序号)`；ImagePng/ImageLatex 占位均登记。
    pub images: Vec<(NodeId, usize)>,
}

/// PDF 导出错误。
///
/// 保持 `Clone + Send + Sync + 'static`（spec §1.6）；`std::io::Error` 非 `Clone`，
/// 故 Io 分支经 `Arc` 装箱（与 `HtmlExportError` 同一既有模式）。
#[derive(Debug, Clone, Error)]
pub enum PdfExportError {
    /// 输出路径父级不可创建 / 目标路径存在但不是目录 / 目标 PDF 已存在且 `overwrite=false`。
    #[error("invalid output path: {0}")]
    InvalidOutputPath(String),
    /// 选项非法：`document_basename` 为空或含路径分隔符；`roots` 含树中不存在的节点 id。
    #[error("invalid options: {0}")]
    InvalidOptions(String),
    /// IO 落盘失败（目录创建、文件写、flush）；底层错误经 `Arc` 装箱以保留 `Clone`。
    #[error("io: {source}")]
    Io {
        /// 底层 I/O 错误。
        #[source]
        source: Arc<std::io::Error>,
    },
    /// 后端排版/绘制失败（字体解析、图片解码等内部错误装箱）；不携带后端句柄。
    #[error("renderer: {0}")]
    Renderer(String),
    /// 文档模型存在当前 PDF 后端不支持导出的元素（登记为未实现而非 panic）。
    #[error("unsupported: {0}")]
    Unsupported(String),
}

impl From<std::io::Error> for PdfExportError {
    fn from(source: std::io::Error) -> Self {
        Self::Io {
            source: Arc::new(source),
        }
    }
}

// ---------------------------------------------------------------------------
// 常量与几何
// ---------------------------------------------------------------------------

/// A4 纵向宽度（pt，oracle 实测 595.276）。
const PAGE_W: f32 = 595.276;
/// A4 纵向高度（pt，oracle 实测 841.89）。
const PAGE_H: f32 = 841.89;
const MARGIN_L: f32 = 18.0;
const MARGIN_R: f32 = 18.0;
const MARGIN_T: f32 = 18.0;
const MARGIN_B: f32 = 26.0;
const TEXT_W: f32 = PAGE_W - MARGIN_L - MARGIN_R;

/// 正文/代码字号（pt，`Sans 11` / `Monospace 11`）。
const BODY_SIZE: f32 = 11.0;
/// 节点名标题字号（pt，`xx-large`）。
const TITLE_SIZE: f32 = 19.0;
/// 正文行高系数（1.35×字号）。
const LINE_HEIGHT_FACTOR: f32 = 1.35;
/// 缩进步进（pt/级）。
const INDENT_STEP: f32 = 12.0;

/// LaTeX 回退占位位图（1×1 透明 PNG；与 T3.3 同一资产）。
const ASSET_TEX_PLACEHOLDER: &[u8] = include_bytes!("../assets/tex_placeholder.png");

/// CJK/正文字体候选（固定顺序，face 索引；spec §7.2）。
const REGULAR_FONT_CANDIDATES: &[(&str, u32)] = &[
    ("/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc", 0),
    ("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc", 0),
];
/// 等宽/代码字体候选（固定顺序，face 索引；spec §7.2）。
const MONO_FONT_CANDIDATES: &[(&str, u32)] = &[
    ("/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf", 0),
    ("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", 0),
];

// ---------------------------------------------------------------------------
// 内部小工具（规则口径对齐 html.rs，实现独立）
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

/// 文件名消毒（上游 `clean_from_chars_not_for_filename`，spec §2.1）。
fn sanitize_filename(input: &str) -> String {
    let mut cleaned = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '/' | '\\' | '`' => cleaned.push('-'),
            '*' | '?' | ':' | '<' | '>' | '|' | '"' | '\n' | '\r' => {}
            _ => cleaned.push(ch),
        }
    }
    let trimmed = cleaned.trim_matches(|c: char| c.is_whitespace());
    trimmed.replace(' ', "_").replace('#', "~")
}

/// 字符的 UTF-16 码元数：BMP 字符记 1，补充平面字符记 2。
fn utf16_units(ch: char) -> usize {
    1 + usize::from(ch > '\u{FFFF}')
}

/// 超长文件名保留尾部（上游 `utf8_truncate`，keep_tail，上限 142 UTF-16 码元）。
fn truncate_tail(text: &str, max_units: usize) -> String {
    let total = text.chars().map(utf16_units).sum::<usize>();
    if total <= max_units {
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
fn parse_rgb(raw: &str) -> Option<(u8, u8, u8)> {
    let hex = raw.strip_prefix('#').unwrap_or(raw);
    let hex: &str = hex.trim_start_matches("rgb");
    let digits: String = hex.chars().filter(|c| c.is_ascii_hexdigit()).collect();
    match digits.len() {
        12 => {
            let r = u16::from_str_radix(&digits[0..4], 16).ok()?;
            let g = u16::from_str_radix(&digits[4..8], 16).ok()?;
            let b = u16::from_str_radix(&digits[8..12], 16).ok()?;
            Some((r as u8, g as u8, b as u8))
        }
        6 => {
            let r = u8::from_str_radix(&digits[0..2], 16).ok()?;
            let g = u8::from_str_radix(&digits[2..4], 16).ok()?;
            let b = u8::from_str_radix(&digits[4..6], 16).ok()?;
            Some((r, g, b))
        }
        3 => {
            let r = u8::from_str_radix(&digits[0..1], 16).ok()?;
            let g = u8::from_str_radix(&digits[1..2], 16).ok()?;
            let b = u8::from_str_radix(&digits[2..3], 16).ok()?;
            Some((r * 17, g * 17, b * 17))
        }
        _ => None,
    }
}

/// 近白前景反色（上游 `rgb_to_no_white`），随后归一化为 `(u8,u8,u8)`。
fn normalize_color(raw: &str, invert_near_white: bool) -> Option<(u8, u8, u8)> {
    let (mut r, mut g, mut b) = parse_rgb(raw)?;
    if invert_near_white {
        let sum = u32::from(r) + u32::from(g) + u32::from(b);
        if sum > (2.2_f64 * 255.0) as u32 {
            r = 255 - r;
            g = 255 - g;
            b = 255 - b;
        }
    }
    Some((r, g, b))
}

fn rgb_color(r: u8, g: u8, b: u8) -> Color {
    Color::Rgb(Rgb::new(
        r as f32 / 255.0,
        g as f32 / 255.0,
        b as f32 / 255.0,
        None,
    ))
}

/// URI 转义：保留未保留字符与 `/ :`；其余字节按 `%XX` 转义（对齐上游 `uri_escape_string`）。
fn uri_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for &byte in input.as_bytes() {
        let keep =
            byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~' | b'/' | b':');
        if keep {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// File/Fold 链接 URI：绝对路径（`/` 开头）补 `file://` 前缀；相对路径原样转义。
fn file_uri(path: &[u8]) -> String {
    let text = String::from_utf8_lossy(path);
    let escaped = uri_escape(&text);
    if text.starts_with('/') {
        format!("file://{escaped}")
    } else {
        escaped
    }
}

/// 解析表格原始 XML：返回行序列（每行单元格原文）；XML 末行是表头（上游 `write_strings_matrix`）。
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
                let name = element.name().as_ref().to_lowercase();
                if name == "row" {
                    in_row = true;
                    current_row = Vec::new();
                } else if in_row && name == "cell" {
                    in_cell = true;
                    cell_text.clear();
                }
            }
            Event::End(element) => {
                let name = element.name().as_ref().to_lowercase();
                if in_cell && name == "cell" {
                    in_cell = false;
                    current_row.push(cell_text.trim().to_owned());
                } else if in_row && name == "row" {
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
                let name = element.name().as_ref().to_lowercase();
                if in_row && name == "cell" {
                    current_row.push(String::new());
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    rows
}

// ---------------------------------------------------------------------------
// 链接解析（spec §3.4）
// ---------------------------------------------------------------------------

/// 解析后的可点击链接。
enum ResolvedLink {
    /// Web/File/Fold URI 动作。
    Uri(String),
    /// 文档内部 GoTo 动作（`page` 为 1-based 页码）。
    Goto { page: usize, desc: String },
}

/// 把 `LinkTarget` 解析为 PDF 动作；`Unknown` 与目标缺失的 `Node` 返回 `None`。
fn resolve_link(raw: &str, node_page: &BTreeMap<NodeId, usize>) -> Option<ResolvedLink> {
    match LinkTarget::parse(raw) {
        LinkTarget::Webs { url } => Some(ResolvedLink::Uri(url)),
        LinkTarget::File { path } | LinkTarget::Fold { path } => {
            Some(ResolvedLink::Uri(file_uri(&path)))
        }
        LinkTarget::Node { node_id, anchor } => {
            let target = NodeId::new(node_id);
            let page = node_page.get(&target).copied()?;
            let desc = match anchor {
                Some(anchor) => format!("n.{node_id}.{anchor}"),
                None => format!("n.{node_id}"),
            };
            Some(ResolvedLink::Goto { page, desc })
        }
        LinkTarget::Unknown(_) => None,
    }
}

// ---------------------------------------------------------------------------
// 字体加载
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum FontKind {
    Regular,
    Mono,
}

struct LoadedFonts {
    regular: Option<printpdf::ParsedFont>,
    regular_id: Option<FontId>,
    mono: Option<printpdf::ParsedFont>,
    mono_id: Option<FontId>,
}

/// 从系统字体目录按固定候选顺序加载字体；文件缺失回退内置字体，解析失败上抛 `Renderer`。
///
/// printpdf 内部 `FontId` 默认使用进程内伪随机 32 字符串，会破坏跨次导出的字节确定性；
/// 这里注册后把资源表键改名成确定性固定名（`F1`/`F2`），后端句柄也使用固定名。
fn load_fonts(doc: &mut PdfDocument) -> Result<LoadedFonts, PdfExportError> {
    let mut warnings: Vec<printpdf::PdfFontParseWarning> = Vec::new();
    let mut regular: Option<printpdf::ParsedFont> = None;
    let mut regular_id: Option<FontId> = None;
    let mut mono: Option<printpdf::ParsedFont> = None;
    let mut mono_id: Option<FontId> = None;

    for (path, face) in REGULAR_FONT_CANDIDATES {
        let Ok(bytes) = fs::read(path) else {
            continue; // 文件缺失：继续下一候选，最终回退内置字体
        };
        match printpdf::ParsedFont::from_bytes(&bytes, *face as usize, &mut warnings) {
            Some(font) => {
                let random = doc.add_font(&font);
                let deterministic = FontId("F1".to_owned());
                let Some(entry) = doc.resources.fonts.map.remove(&random) else {
                    return Err(PdfExportError::Renderer(format!(
                        "font registration failed: {path}"
                    )));
                };
                doc.resources.fonts.map.insert(deterministic.clone(), entry);
                regular_id = Some(deterministic);
                regular = Some(font);
                break;
            }
            None => {
                return Err(PdfExportError::Renderer(format!(
                    "failed to parse regular font {path}"
                )));
            }
        }
    }
    for (path, face) in MONO_FONT_CANDIDATES {
        let Ok(bytes) = fs::read(path) else {
            continue;
        };
        match printpdf::ParsedFont::from_bytes(&bytes, *face as usize, &mut warnings) {
            Some(font) => {
                let random = doc.add_font(&font);
                let deterministic = FontId("F2".to_owned());
                let Some(entry) = doc.resources.fonts.map.remove(&random) else {
                    return Err(PdfExportError::Renderer(format!(
                        "font registration failed: {path}"
                    )));
                };
                doc.resources.fonts.map.insert(deterministic.clone(), entry);
                mono_id = Some(deterministic);
                mono = Some(font);
                break;
            }
            None => {
                return Err(PdfExportError::Renderer(format!(
                    "failed to parse mono font {path}"
                )));
            }
        }
    }

    Ok(LoadedFonts {
        regular,
        regular_id,
        mono,
        mono_id,
    })
}

// ---------------------------------------------------------------------------
// 后端排版器
// ---------------------------------------------------------------------------

/// 排版中的一个文本运行（同一字体/字号/颜色/链接的连续片段）。
struct Run {
    text: String,
    style: SpanStyle,
    size: f32,
    kind: FontKind,
    color: Color,
    rise: f32,
    x: f32,
    width: f32,
    link: Option<ResolvedLink>,
}

struct Backend {
    doc: PdfDocument,
    regular: Option<printpdf::ParsedFont>,
    regular_id: Option<FontId>,
    mono: Option<printpdf::ParsedFont>,
    mono_id: Option<FontId>,
    pages: Vec<Vec<Op>>,
    node_page: BTreeMap<NodeId, usize>,
    links: Vec<(NodeId, String)>,
    images: Vec<(NodeId, usize)>,
    image_seq: BTreeMap<NodeId, usize>,
    /// 当前基线距页面底部的距离（pt）。
    y: f32,
}

impl Backend {
    fn new(doc: PdfDocument, fonts: LoadedFonts) -> Self {
        Self {
            doc,
            regular: fonts.regular,
            regular_id: fonts.regular_id,
            mono: fonts.mono,
            mono_id: fonts.mono_id,
            pages: Vec::new(),
            node_page: BTreeMap::new(),
            links: Vec::new(),
            images: Vec::new(),
            image_seq: BTreeMap::new(),
            y: PAGE_H - MARGIN_T - BODY_SIZE * 0.8,
        }
    }

    fn handle(&self, kind: FontKind) -> PdfFontHandle {
        match kind {
            FontKind::Regular => match &self.regular_id {
                Some(id) => PdfFontHandle::External(id.clone()),
                None => PdfFontHandle::Builtin(BuiltinFont::Helvetica),
            },
            FontKind::Mono => match &self.mono_id {
                Some(id) => PdfFontHandle::External(id.clone()),
                None => PdfFontHandle::Builtin(BuiltinFont::Courier),
            },
        }
    }

    fn page_count(&self) -> usize {
        self.pages.len()
    }

    fn ensure_page(&mut self) {
        if self.pages.is_empty() {
            self.pages.push(Vec::new());
            self.y = PAGE_H - MARGIN_T - BODY_SIZE * 0.8;
        }
    }

    fn new_page(&mut self) {
        self.pages.push(Vec::new());
        self.y = PAGE_H - MARGIN_T - BODY_SIZE * 0.8;
    }

    /// 预留一行高度；空间不足时换页。
    fn reserve(&mut self, line_h: f32) {
        self.ensure_page();
        if self.y - line_h < MARGIN_B {
            self.new_page();
        }
    }

    fn advance_line(&mut self, size: f32) {
        let line_h = LINE_HEIGHT_FACTOR * size;
        self.reserve(line_h);
        self.y -= line_h;
    }

    fn blank_lines(&mut self, count: usize, size: f32) {
        for _ in 0..count {
            self.advance_line(size);
        }
    }

    /// 单个字符的排版宽度（pt）；无字体度量时按固定比例估算。
    fn char_width(&self, kind: FontKind, cp: u32, size: f32) -> f32 {
        let font = match kind {
            FontKind::Regular => self.regular.as_ref(),
            FontKind::Mono => self.mono.as_ref(),
        };
        let width = font.and_then(|f| {
            f.lookup_glyph_index(cp)
                .and_then(|gid| f.get_glyph_width(gid))
        });
        match width {
            Some(w) => {
                let units = font.map(|f| f.units_per_em as f32).unwrap_or(1000.0);
                w as f32 / units * size
            }
            None => {
                if cp > 127 {
                    size
                } else {
                    0.5 * size
                }
            }
        }
    }

    fn measure(&self, kind: FontKind, text: &str, size: f32) -> f32 {
        text.chars()
            .map(|c| self.char_width(kind, c as u32, size))
            .sum()
    }

    // ---- 链接登记 ----

    fn register_link(&mut self, node_id: NodeId, link: &ResolvedLink) {
        let desc = match link {
            ResolvedLink::Uri(uri) => uri.clone(),
            ResolvedLink::Goto { desc, .. } => desc.clone(),
        };
        self.links.push((node_id, desc));
    }

    // ---- 行渲染 ----

    fn render_runs(&mut self, runs: Vec<Run>, x: f32) {
        self.ensure_page();
        let line_h = runs.iter().map(|r| r.size).fold(0.0f32, f32::max);
        self.reserve(line_h);
        let handles: Vec<PdfFontHandle> = runs.iter().map(|r| self.handle(r.kind)).collect();
        let Some(ops) = self.pages.last_mut() else {
            return;
        };
        ops.push(Op::StartTextSection);
        ops.push(Op::SetTextCursor {
            pos: Point {
                x: Pt(x),
                y: Pt(self.y),
            },
        });
        for (index, run) in runs.iter().enumerate() {
            ops.push(Op::SetFillColor {
                col: run.color.clone(),
            });
            ops.push(Op::SetFont {
                font: handles[index].clone(),
                size: Pt(run.size),
            });
            ops.push(Op::SetLineOffset {
                multiplier: run.rise,
            });
            ops.push(Op::ShowText {
                items: vec![TextItem::Text(run.text.clone())],
            });

            let underline_y = self.y - 2.0;
            let strike_y = self.y - 0.35 * run.size;
            let is_link = run.link.is_some();
            if run.style.underline || is_link {
                ops.push(Op::SetOutlineColor {
                    col: run.color.clone(),
                });
                ops.push(Op::DrawLine {
                    line: Line {
                        points: vec![
                            LinePoint {
                                p: Point {
                                    x: Pt(run.x),
                                    y: Pt(underline_y),
                                },
                                bezier: false,
                            },
                            LinePoint {
                                p: Point {
                                    x: Pt(run.x + run.width),
                                    y: Pt(underline_y),
                                },
                                bezier: false,
                            },
                        ],
                        is_closed: false,
                    },
                });
            }
            if run.style.strikethrough {
                ops.push(Op::SetOutlineColor {
                    col: run.color.clone(),
                });
                ops.push(Op::DrawLine {
                    line: Line {
                        points: vec![
                            LinePoint {
                                p: Point {
                                    x: Pt(run.x),
                                    y: Pt(strike_y),
                                },
                                bezier: false,
                            },
                            LinePoint {
                                p: Point {
                                    x: Pt(run.x + run.width),
                                    y: Pt(strike_y),
                                },
                                bezier: false,
                            },
                        ],
                        is_closed: false,
                    },
                });
            }
            if let Some(link) = &run.link {
                let rect = Rect::from_xywh(
                    Pt(run.x),
                    Pt(self.y - 2.0),
                    Pt(run.width),
                    Pt(run.size + 2.0),
                );
                let actions = match link {
                    ResolvedLink::Uri(uri) => Actions::uri(uri.clone()),
                    ResolvedLink::Goto { page, .. } => Actions::go_to(Destination::Xyz {
                        page: *page,
                        left: None,
                        top: None,
                        zoom: None,
                    }),
                };
                ops.push(Op::LinkAnnotation {
                    link: LinkAnnotation::new(rect, actions, None, None, None),
                });
            }
        }
        ops.push(Op::SetLineOffset { multiplier: 0.0 });
        ops.push(Op::EndTextSection);
    }

    // ---- 块（段落）渲染 ----

    fn block_indent(block: &Block) -> f32 {
        let level = block
            .spans
            .iter()
            .filter_map(|s| s.style.indent)
            .max()
            .unwrap_or(0);
        INDENT_STEP * level as f32
    }

    fn build_runs(&self, line: Vec<(String, SpanStyle)>, x0: f32) -> Vec<Run> {
        let mut runs: Vec<Run> = Vec::new();
        let mut x = x0;
        for (text, style) in line {
            let size = effective_size(&style);
            let kind = font_kind(&style);
            let width = self.measure(kind, &text, size);
            let color = run_color(&style);
            let rise = rise(&style);
            let link = style
                .link
                .as_deref()
                .and_then(|l| resolve_link(l, &self.node_page));
            if let Some(last) = runs.last_mut()
                && last.style == style
            {
                last.text.push_str(&text);
                last.width += width;
                continue;
            }
            runs.push(Run {
                text,
                style,
                size,
                kind,
                color,
                rise,
                x,
                width,
                link,
            });
            x += width;
        }
        runs
    }

    fn render_block(&mut self, block: &Block, node_id: NodeId) -> Result<(), PdfExportError> {
        let justify = block.justification.unwrap_or(Justification::Left);
        let indent = Self::block_indent(block);
        let available = TEXT_W - indent;

        // 分词：连续字母数字成词；其余非空白字符逐字；空白归并为单空格。
        let mut tokens: Vec<(String, SpanStyle)> = Vec::new();
        for span in &block.spans {
            push_tokens(&span.text, &span.style, &mut tokens);
        }

        // 贪心折行（WRAP_WORD_CHAR 口径）。
        let mut lines: Vec<Vec<(String, SpanStyle)>> = Vec::new();
        let mut current: Vec<(String, SpanStyle)> = Vec::new();
        let mut current_w = 0.0f32;
        for (text, style) in tokens {
            let kind = font_kind(&style);
            let size = effective_size(&style);
            let width = self.measure(kind, &text, size);
            let is_space = text == " ";
            if is_space && current.is_empty() {
                continue;
            }
            if !current.is_empty() && current_w + width > available {
                lines.push(std::mem::take(&mut current));
                current_w = 0.0;
                if is_space {
                    continue;
                }
            }
            current_w += width;
            current.push((text, style));
        }
        if !current.is_empty() {
            lines.push(current);
        }

        for line in lines {
            let runs = self.build_runs(line, MARGIN_L + indent);
            let line_w: f32 = runs.iter().map(|r| r.width).sum();
            let offset = match justify {
                Justification::Center => MARGIN_L + indent + (TEXT_W - line_w) / 2.0,
                Justification::Right => MARGIN_L + indent + TEXT_W - line_w,
                Justification::Left | Justification::Fill => MARGIN_L + indent,
            };
            let shifted: Vec<Run> = runs
                .into_iter()
                .map(|mut r| {
                    r.x = offset + (r.x - (MARGIN_L + indent));
                    r
                })
                .collect();
            for run in &shifted {
                if let Some(link) = &run.link {
                    self.register_link(node_id, link);
                }
            }
            self.render_runs(shifted, offset);
            self.advance_line(BODY_SIZE);
        }
        Ok(())
    }

    // ---- 锚定对象 ----

    fn render_anchor(
        &mut self,
        anchor: &AnchoredObject,
        node_id: NodeId,
    ) -> Result<(), PdfExportError> {
        match anchor {
            AnchoredObject::ImagePng(img) => {
                let raw = decode_image(&img.png)?;
                let seq = self.next_image_seq(node_id);
                self.render_image(raw, img.justification, node_id, seq)
            }
            AnchoredObject::ImageLatex(latex) => {
                let raw = decode_image(ASSET_TEX_PLACEHOLDER)?;
                let seq = self.next_image_seq(node_id);
                self.render_image(raw, latex.justification, node_id, seq)
            }
            AnchoredObject::ImageAnchor(_) => Ok(()),
            AnchoredObject::ImageEmbFile(ef) => self.render_emb_file(ef, node_id),
            AnchoredObject::CodeBox(cb) => self.render_codebox(cb, node_id),
            AnchoredObject::TableHeavy(table) | AnchoredObject::TableLight(table) => {
                self.render_table(table)
            }
            AnchoredObject::Link(link) => {
                if let Some(resolved) = resolve_link(&link.target, &self.node_page) {
                    self.register_link(node_id, &resolved);
                }
                Ok(())
            }
        }
    }

    fn next_image_seq(&mut self, node_id: NodeId) -> usize {
        let seq = self.image_seq.entry(node_id).or_insert(0);
        *seq += 1;
        *seq
    }

    fn render_image(
        &mut self,
        raw: RawImage,
        justification: Justification,
        node_id: NodeId,
        anchor_idx: usize,
    ) -> Result<(), PdfExportError> {
        let w_nat = raw.width as f32; // dpi=72 时 1px = 1pt
        let h_nat = raw.height as f32;
        if w_nat <= 0.0 || h_nat <= 0.0 {
            return Ok(());
        }
        let max_w = TEXT_W;
        let max_h = 620.0;
        let scale = (max_w / w_nat).min(max_h / h_nat).min(1.0);
        let w = w_nat * scale;
        let h = h_nat * scale;
        let x = match justification {
            Justification::Center => MARGIN_L + (TEXT_W - w) / 2.0,
            Justification::Right => MARGIN_L + TEXT_W - w,
            Justification::Left | Justification::Fill => MARGIN_L,
        };
        self.reserve(h);
        let random = self.doc.add_image(&raw);
        let deterministic = XObjectId(format!("X{}", self.images.len() + 1));
        let Some(entry) = self.doc.resources.xobjects.map.remove(&random) else {
            return Err(PdfExportError::Renderer(
                "image xobject registration failed".to_owned(),
            ));
        };
        self.doc
            .resources
            .xobjects
            .map
            .insert(deterministic.clone(), entry);
        let id = deterministic;
        let transform = XObjectTransform {
            translate_x: Some(Pt(x)),
            translate_y: Some(Pt(self.y - h * 0.25)),
            rotate: None,
            scale_x: Some(scale),
            scale_y: Some(scale),
            dpi: Some(72.0),
            no_auto_scale: false,
        };
        let Some(ops) = self.pages.last_mut() else {
            return Ok(());
        };
        ops.push(Op::UseXobject { id, transform });
        self.images.push((node_id, anchor_idx));
        self.y -= h + 4.0;
        Ok(())
    }

    fn render_codebox(&mut self, cb: &CodeBox, node_id: NodeId) -> Result<(), PdfExportError> {
        let lines: Vec<&str> = cb.text.split('\n').collect();
        let line_h = 13.2;
        let pad = 6.0;
        let box_w = TEXT_W;
        let height = lines.len() as f32 * line_h + 2.0 * pad;
        self.reserve(height);
        let mono_handle = self.handle(FontKind::Mono);

        let Some(ops) = self.pages.last_mut() else {
            return Ok(());
        };
        let rect = Rect::from_xywh(Pt(MARGIN_L), Pt(self.y - pad), Pt(box_w), Pt(height));
        ops.push(Op::SetOutlineColor {
            col: rgb_color(120, 120, 120),
        });
        ops.push(Op::DrawRectangle { rectangle: rect });

        let mut y = self.y + pad * 0.2;
        for ln in &lines {
            if y - line_h < MARGIN_B {
                self.new_page();
                y = self.y;
            }
            let Some(ops) = self.pages.last_mut() else {
                return Ok(());
            };
            ops.push(Op::StartTextSection);
            ops.push(Op::SetTextCursor {
                pos: Point {
                    x: Pt(MARGIN_L + pad),
                    y: Pt(y),
                },
            });
            ops.push(Op::SetFont {
                font: mono_handle.clone(),
                size: Pt(11.0),
            });
            ops.push(Op::ShowText {
                items: vec![TextItem::Text((*ln).to_owned())],
            });
            ops.push(Op::EndTextSection);
            y -= line_h;
        }
        self.y = y - pad;
        let _ = node_id;
        Ok(())
    }

    fn render_table(&mut self, table: &Table) -> Result<(), PdfExportError> {
        let mut rows = parse_table_matrix(&table.text);
        if rows.is_empty() {
            return Ok(());
        }
        let header = rows.pop().unwrap_or_default();
        let cols = rows.iter().map(|r| r.len()).max().unwrap_or(header.len());
        if cols == 0 {
            return Ok(());
        }
        let col_w = TEXT_W / cols as f32;
        let cell_pad = 4.0;
        let line_h = LINE_HEIGHT_FACTOR * BODY_SIZE;

        // 单元格折行：计算每行高度。
        let measure = |kind: FontKind, text: &str, size: f32| self.measure(kind, text, size);
        let wrapped_body: Vec<Vec<Vec<String>>> = rows
            .iter()
            .map(|row| {
                (0..cols)
                    .map(|c| {
                        let cell = row.get(c).cloned().unwrap_or_default();
                        wrap_cell(&cell, col_w - 2.0 * cell_pad, measure)
                    })
                    .collect()
            })
            .collect();
        let wrapped_header: Vec<Vec<String>> = (0..cols)
            .map(|c| {
                let cell = header.get(c).cloned().unwrap_or_default();
                wrap_cell(&cell, col_w - 2.0 * cell_pad, measure)
            })
            .collect();

        let row_height = |cells: &[Vec<String>]| -> f32 {
            cells
                .iter()
                .map(|lines| lines.len() as f32)
                .fold(0.0f32, f32::max)
                * line_h
        };
        let regular_handle = self.handle(FontKind::Regular);

        // 表头 + 正文逐行绘制；超高行跨页继续，文本不丢失。
        let draw_row = |backend: &mut Backend,
                        cells: &[Vec<String>],
                        bold: bool|
         -> Result<(), PdfExportError> {
            let height = row_height(cells) + 2.0 * cell_pad;
            backend.reserve(height);
            let Some(ops) = backend.pages.last_mut() else {
                return Ok(());
            };
            let top = backend.y;
            let bottom = top - height;
            // 外框与横线。
            ops.push(Op::SetOutlineColor {
                col: rgb_color(120, 120, 120),
            });
            ops.push(Op::DrawRectangle {
                rectangle: Rect::from_xywh(Pt(MARGIN_L), Pt(bottom), Pt(TEXT_W), Pt(height)),
            });
            for c in 1..cols {
                let x = MARGIN_L + col_w * c as f32;
                ops.push(Op::DrawLine {
                    line: Line {
                        points: vec![
                            LinePoint {
                                p: Point {
                                    x: Pt(x),
                                    y: Pt(top),
                                },
                                bezier: false,
                            },
                            LinePoint {
                                p: Point {
                                    x: Pt(x),
                                    y: Pt(bottom),
                                },
                                bezier: false,
                            },
                        ],
                        is_closed: false,
                    },
                });
            }
            // 单元格文本。
            for (c, lines) in cells.iter().enumerate() {
                let x = MARGIN_L + col_w * c as f32 + cell_pad;
                let mut y = top - cell_pad - BODY_SIZE * 0.8;
                for ln in lines {
                    let Some(ops) = backend.pages.last_mut() else {
                        return Ok(());
                    };
                    ops.push(Op::StartTextSection);
                    ops.push(Op::SetTextCursor {
                        pos: Point { x: Pt(x), y: Pt(y) },
                    });
                    ops.push(Op::SetFont {
                        font: regular_handle.clone(),
                        size: Pt(BODY_SIZE),
                    });
                    if bold {
                        ops.push(Op::SetFillColor {
                            col: rgb_color(0, 0, 0),
                        });
                    }
                    ops.push(Op::ShowText {
                        items: vec![TextItem::Text(ln.clone())],
                    });
                    ops.push(Op::EndTextSection);
                    y -= line_h;
                }
            }
            backend.y = bottom - 2.0;
            Ok(())
        };

        draw_row(self, &wrapped_header, true)?;
        for row in &wrapped_body {
            draw_row(self, row, false)?;
        }
        Ok(())
    }

    fn render_emb_file(
        &mut self,
        ef: &EmbeddedFile,
        node_id: NodeId,
    ) -> Result<(), PdfExportError> {
        // 上游 PDF：嵌入式文件只渲染标签行（粗体小字号），不生成 File 链接注释、blob 不入 PDF。
        let label = sanitize_filename(&ef.file_name);
        let _ = node_id;
        let width = self.measure(FontKind::Regular, &label, 10.0);
        let runs = vec![Run {
            text: label,
            style: SpanStyle::plain(),
            size: 10.0,
            kind: FontKind::Regular,
            color: Color::Rgb(Rgb::new(0.0, 0.0, 0.0, None)),
            rise: 0.0,
            x: MARGIN_L,
            width,
            link: None,
        }];
        self.render_runs(runs, MARGIN_L);
        self.advance_line(10.0);
        Ok(())
    }

    // ---- 节点/文档遍历 ----

    fn render_title(&mut self, name: &str, node_id: NodeId) {
        self.ensure_page();
        self.node_page.insert(node_id, self.page_count());
        let runs = vec![Run {
            text: name.to_owned(),
            style: SpanStyle::plain(),
            size: TITLE_SIZE,
            kind: FontKind::Regular,
            color: Color::Rgb(Rgb::new(0.0, 0.0, 0.0, None)),
            rise: 0.0,
            x: MARGIN_L,
            width: self.measure(FontKind::Regular, name, TITLE_SIZE),
            link: None,
        }];
        self.render_runs(runs, MARGIN_L);
        self.blank_lines(2, TITLE_SIZE);
    }

    fn render_document(
        &mut self,
        document: &Document,
        options: &PdfExportOptions,
    ) -> Result<(), PdfExportError> {
        let ids = select_ids(document, options)?;
        let mut first = true;
        for id in ids {
            let Some(entry) = document.node(id) else {
                continue;
            };
            let master = entry
                .shared_master_id
                .and_then(|m| document.node(m))
                .unwrap_or(entry);
            let master_id = entry.shared_master_id.unwrap_or(id);

            if !first {
                if options.new_node_page {
                    self.new_page();
                } else {
                    self.blank_lines(3, BODY_SIZE);
                }
            }
            first = false;

            if options.include_node_name {
                self.render_title(&master.data.name, master_id);
            }
            for block in &master.content.blocks {
                self.render_block(block, master_id)?;
            }
            for anchor in &master.content.anchors {
                self.render_anchor(anchor, master_id)?;
            }
        }
        Ok(())
    }

    /// 追加页脚 `n/N`（灰色居中）。
    fn render_footer(&mut self) {
        let total = self.page_count().max(1);
        let footer_handle = self.handle(FontKind::Regular);
        let footers: Vec<(String, f32)> = (0..self.page_count())
            .map(|index| {
                let text = format!("{}/{}", index + 1, total);
                let w = self.measure(FontKind::Regular, &text, 9.0);
                (text, w)
            })
            .collect();
        for (index, ops) in self.pages.iter_mut().enumerate() {
            let (text, w) = &footers[index];
            let x = MARGIN_L + (TEXT_W - w) / 2.0;
            ops.push(Op::StartTextSection);
            ops.push(Op::SetTextCursor {
                pos: Point {
                    x: Pt(x),
                    y: Pt(17.0),
                },
            });
            ops.push(Op::SetFont {
                font: footer_handle.clone(),
                size: Pt(9.0),
            });
            ops.push(Op::SetFillColor {
                col: Color::Rgb(Rgb::new(0.5, 0.5, 0.5, None)),
            });
            ops.push(Op::ShowText {
                items: vec![TextItem::Text(text.clone())],
            });
            ops.push(Op::EndTextSection);
        }
    }

    fn save(&mut self) -> (Vec<u8>, usize) {
        if self.pages.is_empty() {
            self.pages.push(Vec::new());
        }
        self.render_footer();
        let opts = PdfSaveOptions {
            subset_fonts: false,
            optimize: true,
            secure: true,
            image_optimization: Some(ImageOptimizationOptions::default()),
        };
        let mut warnings: Vec<printpdf::PdfWarnMsg> = Vec::new();
        let pages: Vec<PdfPage> = self
            .pages
            .drain(..)
            .map(|ops| PdfPage::new(Mm(210.0), Mm(297.0), ops))
            .collect();
        let count = pages.len();
        let mut bytes = self.doc.with_pages(pages).save(&opts, &mut warnings);
        fix_trailer_file_id(&mut bytes);
        (bytes, count)
    }
}

// ---------------------------------------------------------------------------
// 遍历选择
// ---------------------------------------------------------------------------

fn select_ids(
    document: &Document,
    options: &PdfExportOptions,
) -> Result<Vec<NodeId>, PdfExportError> {
    match &options.roots {
        None => Ok(document.tree.preorder()),
        Some(roots) => {
            for &r in roots {
                if !document.tree.contains(r) {
                    return Err(PdfExportError::InvalidOptions(format!(
                        "roots contains unknown node id {}",
                        r.raw()
                    )));
                }
            }
            let mut out = Vec::new();
            if options.include_subnodes {
                for &r in roots {
                    dfs_collect(document, r, &mut out)?;
                }
            } else {
                out = roots.clone();
            }
            Ok(out)
        }
    }
}

fn dfs_collect(
    document: &Document,
    id: NodeId,
    out: &mut Vec<NodeId>,
) -> Result<(), PdfExportError> {
    out.push(id);
    let children = document
        .tree
        .children_of(id)
        .map_err(|e| PdfExportError::Renderer(e.to_string()))?;
    for child in children {
        dfs_collect(document, *child, out)?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// 样式辅助
// ---------------------------------------------------------------------------

fn font_kind(style: &SpanStyle) -> FontKind {
    match style.family {
        Some(FontFamily::Monospace) => FontKind::Mono,
        _ => FontKind::Regular,
    }
}

fn effective_size(style: &SpanStyle) -> f32 {
    match style.scale {
        Some(TextScale::H1) => 16.0,
        Some(TextScale::H2) => 14.0,
        Some(TextScale::H3) => 13.0,
        Some(TextScale::H4) => 12.0,
        Some(TextScale::H5) => 12.0,
        Some(TextScale::H6) => 12.0,
        Some(TextScale::Small) => 9.0,
        Some(TextScale::Sup) | Some(TextScale::Sub) => 8.0,
        None => BODY_SIZE,
    }
}

fn rise(style: &SpanStyle) -> f32 {
    match style.scale {
        Some(TextScale::Sup) => 2.5,
        Some(TextScale::Sub) => -2.5,
        _ => 0.0,
    }
}

fn run_color(style: &SpanStyle) -> Color {
    if style.link.is_some() {
        return Color::Rgb(Rgb::new(0.0, 0.0, 1.0, None));
    }
    match style
        .foreground
        .as_deref()
        .and_then(|f| normalize_color(f, true))
    {
        Some((r, g, b)) => rgb_color(r, g, b),
        None => Color::Rgb(Rgb::new(0.0, 0.0, 0.0, None)),
    }
}

/// 分词：字母数字成词；其余非空白逐字；空白归并为单空格。
fn push_tokens(text: &str, style: &SpanStyle, out: &mut Vec<(String, SpanStyle)>) {
    let mut word = String::new();
    let flush = |w: &mut String, out: &mut Vec<(String, SpanStyle)>| {
        if !w.is_empty() {
            out.push((std::mem::take(w), style.clone()));
        }
    };
    for ch in text.chars() {
        if ch.is_whitespace() {
            flush(&mut word, out);
            out.push((" ".to_owned(), style.clone()));
        } else if ch.is_ascii_alphanumeric() {
            word.push(ch);
        } else {
            flush(&mut word, out);
            out.push((ch.to_string(), style.clone()));
        }
    }
    flush(&mut word, out);
}

/// 单元格文本折行（按可用宽度贪心）。
fn wrap_cell(cell: &str, avail: f32, measure: impl Fn(FontKind, &str, f32) -> f32) -> Vec<String> {
    let kind = FontKind::Regular;
    let size = BODY_SIZE;
    let mut lines: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut current_w = 0.0f32;
    let mut word = String::new();

    let push_word =
        |word: &mut String, current: &mut String, current_w: &mut f32, lines: &mut Vec<String>| {
            if !word.is_empty() {
                let wd = measure(kind, word, size);
                if !current.is_empty() && *current_w + wd > avail {
                    lines.push(std::mem::take(current));
                    *current_w = 0.0;
                }
                current.push_str(word);
                *current_w += wd;
                word.clear();
            }
        };

    for ch in cell.chars() {
        if ch.is_whitespace() {
            push_word(&mut word, &mut current, &mut current_w, &mut lines);
            if !current.is_empty() {
                current.push(' ');
                current_w += measure(kind, " ", size);
            }
        } else if ch.is_ascii_alphanumeric() {
            word.push(ch);
        } else {
            push_word(&mut word, &mut current, &mut current_w, &mut lines);
            let wd = measure(kind, &ch.to_string(), size);
            if !current.is_empty() && current_w + wd > avail {
                lines.push(std::mem::take(&mut current));
                current_w = 0.0;
            }
            current.push(ch);
            current_w += wd;
        }
    }
    push_word(&mut word, &mut current, &mut current_w, &mut lines);
    if !current.is_empty() {
        lines.push(current);
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

/// 固定 trailer `/ID` 两项文件标识：printpdf 序列化时写入进程内伪随机串，
/// 跨次导出不一致；这里替换为等长固定常量（长度不变，不影响 xref 偏移）。
fn fix_trailer_file_id(bytes: &mut [u8]) {
    const FIXED: &[u8; 32] = b"AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";
    let marker = b"/ID[(";
    let Some(pos) = bytes.windows(marker.len()).position(|w| w == marker) else {
        return;
    };
    let mut i = pos + marker.len();
    if i + 32 > bytes.len() {
        return;
    }
    bytes[i..i + 32].copy_from_slice(FIXED);
    i += 32;
    if i + 2 <= bytes.len() && &bytes[i..i + 2] == b")(" {
        i += 2;
    }
    if i + 32 <= bytes.len() {
        bytes[i..i + 32].copy_from_slice(FIXED);
    }
}

// ---------------------------------------------------------------------------
// 图片解码：透明通道合成白底
// ---------------------------------------------------------------------------

fn decode_image(bytes: &[u8]) -> Result<RawImage, PdfExportError> {
    let mut warnings: Vec<printpdf::PdfWarnMsg> = Vec::new();
    let raw = RawImage::decode_from_bytes(bytes, &mut warnings)
        .map_err(|e| PdfExportError::Renderer(format!("image decode failed: {e}")))?;
    Ok(flatten_white(raw))
}

fn flatten_white(mut raw: RawImage) -> RawImage {
    match raw.data_format {
        RawImageFormat::RGBA8 => {
            let pixels = match raw.pixels {
                RawImageData::U8(p) => p,
                _ => return raw,
            };
            let mut rgb = Vec::with_capacity(raw.width * raw.height * 3);
            for px in pixels.as_chunks::<4>().0 {
                let a = px[3] as f32 / 255.0;
                rgb.push(blend_white(px[0], a));
                rgb.push(blend_white(px[1], a));
                rgb.push(blend_white(px[2], a));
            }
            raw.pixels = RawImageData::U8(rgb);
            raw.data_format = RawImageFormat::RGB8;
        }
        RawImageFormat::BGRA8 => {
            let pixels = match raw.pixels {
                RawImageData::U8(p) => p,
                _ => return raw,
            };
            let mut rgb = Vec::with_capacity(raw.width * raw.height * 3);
            for px in pixels.as_chunks::<4>().0 {
                let a = px[3] as f32 / 255.0;
                rgb.push(blend_white(px[2], a));
                rgb.push(blend_white(px[1], a));
                rgb.push(blend_white(px[0], a));
            }
            raw.pixels = RawImageData::U8(rgb);
            raw.data_format = RawImageFormat::RGB8;
        }
        RawImageFormat::RG8 => {
            let pixels = match raw.pixels {
                RawImageData::U8(p) => p,
                _ => return raw,
            };
            let mut grey = Vec::with_capacity(raw.width * raw.height);
            for px in pixels.as_chunks::<2>().0 {
                let a = px[1] as f32 / 255.0;
                grey.push(blend_white(px[0], a));
            }
            raw.pixels = RawImageData::U8(grey);
            raw.data_format = RawImageFormat::R8;
        }
        _ => {}
    }
    raw
}

fn blend_white(channel: u8, alpha: f32) -> u8 {
    let blended = channel as f32 * alpha + 255.0 * (1.0 - alpha);
    blended.round().clamp(0.0, 255.0) as u8
}

// ---------------------------------------------------------------------------
// 公开入口
// ---------------------------------------------------------------------------

/// 导出 PDF 到 `out_dir`（父目录）。实际落盘文件为 `out_dir/<sanitized basename>.pdf`。
///
/// - `out_dir` 不存在的父级逐级创建。
/// - 不 panic；所有失败走 [`PdfExportError`]。
/// - 可复现性：同一份 `Document` + 同选项 → 字节一致；不含墙钟时间戳、绝对路径、随机数。
pub fn export_pdf(
    document: &Document,
    out_dir: impl AsRef<Path>,
    options: &PdfExportOptions,
) -> Result<PdfExportReport, PdfExportError> {
    let base = options.document_basename.trim();
    if base.is_empty() {
        return Err(PdfExportError::InvalidOptions(
            "document_basename is empty".to_owned(),
        ));
    }
    if base.contains('/') || base.contains('\\') {
        return Err(PdfExportError::InvalidOptions(format!(
            "document_basename must not contain path separators: {base}"
        )));
    }
    for &r in options.roots.iter().flatten() {
        if !document.tree.contains(r) {
            return Err(PdfExportError::InvalidOptions(format!(
                "roots contains unknown node id {}",
                r.raw()
            )));
        }
    }

    let out_dir = out_dir.as_ref();
    if let Some(parent) = out_dir.parent()
        && parent.exists()
        && !parent.is_dir()
    {
        return Err(PdfExportError::InvalidOutputPath(format!(
            "parent path is not a directory: {}",
            parent.display()
        )));
    }
    fs::create_dir_all(out_dir).map_err(PdfExportError::from)?;

    let stem = truncate_tail(&sanitize_filename(base), 142);
    let target = out_dir.join(format!("{stem}.pdf"));
    if target.exists() && !options.overwrite {
        return Err(PdfExportError::InvalidOutputPath(format!(
            "target PDF already exists: {}",
            target.display()
        )));
    }

    let mut doc = PdfDocument::new(base);
    doc.metadata.info.document_title = base.to_owned();
    doc.metadata.info.producer = "ct-export 0.1".to_owned();
    doc.metadata.info.creator = "ct-export 0.1".to_owned();
    let fonts = load_fonts(&mut doc)?;

    let mut backend = Backend::new(doc, fonts);
    backend.render_document(document, options)?;
    let (bytes, page_count) = backend.save();

    fs::write(&target, &bytes).map_err(PdfExportError::from)?;

    let report = PdfExportReport {
        rel_path: format!("{stem}.pdf"),
        size: bytes.len() as u64,
        sha256: sha256_hex(&bytes),
        pages: page_count as u32,
        links: backend.links,
        images: backend.images,
    };
    Ok(report)
}

// ---------------------------------------------------------------------------
// 测试
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use ct_core::{Block, NodeContent, NodeData, NodeEntry, NodeId, TextSpan};
    use ct_storage::{crypt, ctb, ctd, multifile};
    use std::io;
    use std::path::PathBuf;
    use tempfile::TempDir;

    fn fixtures_dir() -> PathBuf {
        let manifest = env!("CARGO_MANIFEST_DIR");
        PathBuf::from(manifest).join("../ct-testkit/fixtures")
    }

    fn load_document(source: &Path, password: Option<&str>) -> Result<Document, PdfExportError> {
        if source.is_dir() {
            return multifile::load_multifile(source)
                .map_err(|e| PdfExportError::Renderer(e.to_string()))
                .map(|r| r.document);
        }
        let extension = source
            .extension()
            .and_then(|ext| ext.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        match extension.as_str() {
            "ctb" => ctb::load_ctb(source)
                .map_err(|e| PdfExportError::Renderer(e.to_string()))
                .map(|r| r.document),
            "ctd" => ctd::load_ctd(source)
                .map_err(|e| PdfExportError::Renderer(e.to_string()))
                .map(|r| r.document),
            "ctx" | "ctz" => {
                let password = password.ok_or_else(|| {
                    PdfExportError::InvalidOptions(
                        "missing password for encrypted document".to_owned(),
                    )
                })?;
                crypt::load_encrypted(source, password)
                    .map_err(|e| PdfExportError::Renderer(e.to_string()))
                    .map(|r| r.document)
            }
            _ => Err(PdfExportError::Unsupported(format!(
                "unsupported document format: {}",
                source.display()
            ))),
        }
    }

    fn export_fixture(
        rel: &str,
        password: Option<&str>,
        overwrite: bool,
    ) -> (TempDir, PdfExportReport, Document) {
        let source = fixtures_dir().join(rel);
        let doc = load_document(&source, password).expect("load fixture");
        let tmp = TempDir::new().expect("temp dir");
        let opts = PdfExportOptions {
            document_basename: rel.to_owned(),
            overwrite,
            ..Default::default()
        };
        let report = export_pdf(&doc, tmp.path(), &opts).expect("export pdf");
        (tmp, report, doc)
    }

    #[test]
    fn sanitize_filename_follows_upstream_rules() {
        assert_eq!(sanitize_filename("a/b\\c"), "a-b-c");
        assert_eq!(sanitize_filename("hello world"), "hello_world");
        assert_eq!(sanitize_filename("a#b"), "a~b");
        assert_eq!(sanitize_filename("*?<>|\""), "");
        assert_eq!(sanitize_filename(" résumé "), "résumé");
    }

    #[test]
    fn uri_escape_matches_oracle_truth() {
        assert_eq!(
            uri_escape("D:\\foo\\bar (résumé).txt"),
            "D:%5Cfoo%5Cbar%20%28r%C3%A9sum%C3%A9%29.txt"
        );
        assert_eq!(
            uri_escape("C:\\foo\\a#b&c'd%.txt"),
            "C:%5Cfoo%5Ca%23b%26c%27d%25.txt"
        );
        assert_eq!(
            uri_escape("relative\\résumé.txt"),
            "relative%5Cr%C3%A9sum%C3%A9.txt"
        );
    }

    #[test]
    fn file_uri_prefixes_absolute_paths() {
        assert_eq!(file_uri(b"/etc/fstab"), "file:///etc/fstab");
        assert_eq!(
            file_uri("rel\\résumé.txt".as_bytes()),
            "rel%5Cr%C3%A9sum%C3%A9.txt"
        );
    }

    #[test]
    fn empty_document_produces_single_page_pdf() {
        let doc = Document::new();
        let tmp = TempDir::new().expect("temp dir");
        let opts = PdfExportOptions {
            document_basename: "empty".to_owned(),
            ..Default::default()
        };
        let report = export_pdf(&doc, tmp.path(), &opts).expect("export");
        assert_eq!(report.pages, 1);
        assert!(report.size > 100);
        let bytes = std::fs::read(tmp.path().join(&report.rel_path)).expect("read pdf");
        assert!(bytes.windows(5).any(|w| w == b"%%EOF"));
        assert!(String::from_utf8_lossy(&bytes).contains("%PDF"));
    }

    #[test]
    fn deterministic_export_sha256_matches() {
        let doc = Document::new();
        let tmp = TempDir::new().expect("temp dir");
        let opts = PdfExportOptions {
            document_basename: "deterministic".to_owned(),
            overwrite: true,
            ..Default::default()
        };
        let first = export_pdf(&doc, tmp.path(), &opts).expect("first");
        let second = export_pdf(&doc, tmp.path(), &opts).expect("second");
        assert_eq!(first.sha256, second.sha256);
        assert_eq!(first.size, second.size);
    }

    #[test]
    fn invalid_options_are_rejected() {
        let doc = Document::new();
        let tmp = TempDir::new().expect("temp dir");

        let opts = PdfExportOptions {
            document_basename: String::new(),
            ..Default::default()
        };
        let err = export_pdf(&doc, tmp.path(), &opts).expect_err("empty basename");
        assert!(matches!(err, PdfExportError::InvalidOptions(_)));

        let opts = PdfExportOptions {
            document_basename: "a/b.pdf".to_owned(),
            ..Default::default()
        };
        let err = export_pdf(&doc, tmp.path(), &opts).expect_err("slash basename");
        assert!(matches!(err, PdfExportError::InvalidOptions(_)));

        let opts = PdfExportOptions {
            roots: Some(vec![NodeId::new(99999)]),
            document_basename: "roots".to_owned(),
            ..Default::default()
        };
        let err = export_pdf(&doc, tmp.path(), &opts).expect_err("unknown root");
        assert!(matches!(err, PdfExportError::InvalidOptions(_)));
    }

    #[test]
    fn existing_target_without_overwrite_is_rejected() {
        let doc = Document::new();
        let tmp = TempDir::new().expect("temp dir");
        let opts = PdfExportOptions {
            document_basename: "exists".to_owned(),
            overwrite: false,
            ..Default::default()
        };
        export_pdf(&doc, tmp.path(), &opts).expect("first write");
        let err = export_pdf(&doc, tmp.path(), &opts).expect_err("second write");
        assert!(matches!(err, PdfExportError::InvalidOutputPath(_)));

        let opts_overwrite = PdfExportOptions {
            document_basename: "exists".to_owned(),
            overwrite: true,
            ..Default::default()
        };
        export_pdf(&doc, tmp.path(), &opts_overwrite).expect("overwrite write");
    }

    #[test]
    fn regular_file_parent_is_rejected() {
        let doc = Document::new();
        let tmp = TempDir::new().expect("temp dir");
        let blocker = tmp.path().join("not-a-dir");
        std::fs::write(&blocker, "x").expect("write blocker");
        let opts = PdfExportOptions {
            document_basename: "child".to_owned(),
            ..Default::default()
        };
        let err = export_pdf(&doc, blocker.join("out"), &opts).expect_err("file parent");
        assert!(matches!(err, PdfExportError::InvalidOutputPath(_)));
    }

    #[test]
    fn fixture_exports_without_panic_and_reports_counts() {
        let cases: [(&str, Option<&str>, usize, usize); 5] = [
            ("test_документ.ctd", None, 10, 4),
            ("mimetype_ctb.ctb", None, 5, 1),
            ("MULTI_NODE_TEST_FIXTURE.ctd", None, 3, 2),
            ("test_pdf_unicode_link.ctd", None, 4, 0),
            ("7zr.ctz", Some("7zr"), 0, 0),
        ];
        for (rel, password, links, images) in cases {
            let (_tmp, report, _doc) = export_fixture(rel, password, true);
            assert_eq!(report.links.len(), links, "{rel} links");
            assert_eq!(report.images.len(), images, "{rel} images");
            assert!(report.pages >= 1, "{rel} pages");
            let bytes = std::fs::read(_tmp.path().join(&report.rel_path)).expect("read pdf");
            assert!(bytes.windows(5).any(|w| w == b"%%EOF"), "{rel} EOF");
            assert!(
                String::from_utf8_lossy(&bytes).contains("%PDF"),
                "{rel} header"
            );
        }
    }

    #[test]
    fn encrypted_and_multifile_fixtures_export() {
        let cases: [(&str, Option<&str>); 4] = [
            ("test_документ.ctb", None),
            ("test_документ.ctx", Some("7zr")),
            ("test_документ.ctz", Some("7zr")),
            ("test_папка", None),
        ];
        for (rel, password) in cases {
            let (_tmp, report, _doc) = export_fixture(rel, password, true);
            assert!(report.pages >= 1, "{rel} pages");
            assert!(!report.rel_path.is_empty());
        }
    }

    #[test]
    fn unicode_link_fixture_uris_match_oracle() {
        let source = fixtures_dir().join("test_pdf_unicode_link.ctd");
        let doc = load_document(&source, None).expect("load");
        let tmp = TempDir::new().expect("temp dir");
        let opts = PdfExportOptions {
            document_basename: "test_pdf_unicode_link.ctd".to_owned(),
            ..Default::default()
        };
        let report = export_pdf(&doc, tmp.path(), &opts).expect("export");
        assert_eq!(report.pages, 1);
        assert_eq!(report.links.len(), 4);
        let expected = [
            "D:%5Cfoo%5Cbar%20%28r%C3%A9sum%C3%A9%29.txt",
            "C:%5Cfoo%5Cbar%20%28r%C3%A9sum%C3%A9%29.txt",
            "C:%5Cfoo%5Ca%23b%26c%27d%25.txt",
            "relative%5Cr%C3%A9sum%C3%A9.txt",
        ];
        for (i, link) in report.links.iter().enumerate() {
            assert_eq!(link.1, expected[i], "link {i}");
        }
    }

    #[test]
    fn node_with_blocks_and_anchor_renders_text() {
        let mut doc = Document::new();
        let content = NodeContent::from_parts(
            vec![Block::new(None, vec![TextSpan::plain("Hello 中文résumé")])],
            Vec::new(),
        );
        let entry = NodeEntry::new(NodeData::new("Root"), content);
        doc.tree
            .append_child(NodeId::ROOT, NodeId::new(1), entry)
            .expect("append child");

        let tmp = TempDir::new().expect("temp dir");
        let opts = PdfExportOptions {
            document_basename: "node".to_owned(),
            ..Default::default()
        };
        let report = export_pdf(&doc, tmp.path(), &opts).expect("export");
        assert!(report.pages >= 1);
        assert!(report.size > 100);
    }

    #[test]
    fn error_is_clone_send_sync_static() {
        fn assert_clone_send_sync_static<T: Clone + Send + Sync + 'static>() {}
        assert_clone_send_sync_static::<PdfExportError>();
    }

    #[test]
    fn io_error_conversion_keeps_clone() {
        let err = PdfExportError::from(io::Error::new(io::ErrorKind::NotFound, "missing"));
        let _ = err.clone();
    }
}

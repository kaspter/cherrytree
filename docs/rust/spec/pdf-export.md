# PDF 导出规格（T3.4，v1.1，A 阶段冻结 + P2 补充）

> 状态：**spec v1.1（A 阶段定稿 + 2026-12-27 AH 选定 P2 printpdf 0.14.0）**。写域：本文件；B 阶段代码写域见任务卡 `docs/rust/plan/tasks/T3.4.md`。
> 上游基线：`giuspen/cherrytree` `master @ 1d4923ea`（与 `docs/rust/oracle.md` §0 同一基线）。核心模型字段以 `docs/rust/spec/core-model.md` v1.0 为准；富文本 IR/span 样式以 `docs/rust/spec/richtext-markup.md` v1.0 为准；链接结构化类型 `ct_format::LinkTarget`；排版/spike 结论见 `docs/rust/spikes/pdf-typography.md`。
> 本文件只冻结 **PDF 导出契约**（公开 API、落盘布局、分页/字体/文本/链接/图片/代码框/表格语义、验收口径、已知差异与边界）；不实现产品代码，不改 Cargo、fixtures、scripts、status.json、known-diffs。

## 0. 范围、证据等级与复现命令

### 0.1 范围

- 输入：已加载的 `ct_core::Document`（树、节点元数据、`NodeContent{blocks, anchors}`、书签），外加文档源文件 basename（用于 PDF 文件名）与导出选项。
- 输出：**单个 PDF 文件**，落盘在 `<out_dir>/<sanitized basename>.pdf`（对齐上游 `--export_to_pdf_dir` headless 自动路径，`ct_actions_export.cc:246`）。
- 覆盖：整树导出、指定子树（`roots` + `include_subnodes`）、节点名标题、节点间分页/分隔、富文本 span 映射、四类锚定对象（代码框/表格/图片/内嵌文件/锚点）、链接注释（Web/File/Fold/Node 内部锚点）、图片 XObject、LaTeX 占位。
- 不做：`.txt`/`.html` 导出（T3.2/T3.3）；CLI 选项解析与退出码（T3.6）；文档加载/解密/口令（`ct-storage` + T3.6 组装层）；交互式打印对话框与系统打印管线；LaTeX 子进程栅格化；PDF 大纲/书签面板；不引入 `unsafe`；不引入 baseline 之外三方依赖（§5.6）。

### 0.2 证据等级

| 标记 | 含义 |
| --- | --- |
| [S] | 上游源码：`src/ct/ct_export2pdf.cc/.h`（`CtExport2Pango`/`CtExport2Pdf`/`CtPrint` 槽模型、分页、图片/代码框/表格、链接转 URI、页码）、`src/ct/ct_actions_export.cc`（headless 落盘与覆盖语义）、`src/ct/ct_types.h`（`CtExportOptions`）、`src/ct/ct_config.h`/`ct_const.h`（默认字体族）、`src/ct/ct_image.cc`（LaTeX 回退）、`tests/tests_exports.cpp`（PDF 非空/`%%EOF`/链接 URI 真值） |
| [H] | 既有规格：core-model / richtext-markup / html-export（span 映射、颜色反色、链接重写规则复用口径）/ txt-export / known-diffs / oracle.md / acceptance.md；spike `pdf-typography.md` 环境实测与路线对比 |
| [T] | oracle 1.7.4 实测：9 个可加载 fixtures 的 PDF 产物（spike §1.2 矩阵），`pdfinfo`/`pdffonts`/`pdftotext`/pypdf 结构核对 |
| [O] | 上游行为在当前 fixture/oracle 下未完全确认，列入 §5.4 未决项；不据此放宽 §5 比对口径 |
| [R] | 由规格推理或实现约定，尚无独立运行期证据 |

### 0.3 复现命令（仓库根目录；输出只写 `/tmp`，fixtures 只读）

```bash
export PATH="$HOME/.cargo/bin:$PATH" CARGO_NET_OFFLINE=true
# 上游源码取证
sed -n '30,153p'  out/oracle-src/src/ct/ct_export2pdf.h
sed -n '345,402p' out/oracle-src/src/ct/ct_export2pdf.cc
sed -n '630,908p' out/oracle-src/src/ct/ct_export2pdf.cc
sed -n '195,256p' out/oracle-src/src/ct/ct_actions_export.cc
sed -n '148,165p' out/oracle-src/tests/tests_exports.cpp
# oracle 实测（口令 7zr 仅 .ctx/.ctz/7zr.ctz）
bash scripts/oracle/cherrytree.sh crates/ct-testkit/fixtures/test_документ.ctb \
  --export_to_pdf_dir /tmp/ct-t34-oracle
bash scripts/oracle/cherrytree.sh crates/ct-testkit/fixtures/test_pdf_unicode_link.ctd \
  --export_to_pdf_dir /tmp/ct-t34-oracle
# 产物核对
pdfinfo  /tmp/ct-t34-oracle/<fixture>.pdf
pdffonts /tmp/ct-t34-oracle/<fixture>.pdf
pdftotext -layout /tmp/ct-t34-oracle/<fixture>.pdf -
```

### 0.4 既有实现现状

- `crates/ct-export/src/` 现有 `html.rs`、`txt*.rs`；本任务**不得修改**这些文件（§5.6）。
- `crates/ct-export/Cargo.toml` 预置依赖：`base64 / ct-core / ct-format / ct-storage / quick-xml / sha2 / thiserror` + dev `tempfile`；无 PDF/字体/排版 crate。PDF 后端所需依赖按 spike §5 提报，AH 批准前 B 不得写入 `Cargo.toml`/`Cargo.lock`。
- `ct-format` 提供 `LinkTarget::{Webs, Node, File, Fold, Unknown}`；`ct-core` 提供 `Document/NodeTree/NodeEntry/NodeContent/Block/TextSpan/SpanStyle/AnchoredObject` 与 `preorder/children_of/get/parent_of` 遍历。

## 1. 公开 API

### 1.1 模块与导出边界

- B 在 `crates/ct-export/src/` 新增 `pdf.rs`（必要时拆分 `pdf/mod.rs`、`pdf/layout.rs`、`pdf/links.rs`、`pdf/images.rs`）；`lib.rs` 仅追加 `pub mod pdf;`（与 T3.2/T3.3 共存，由 A0 合并时保留双方 `pub mod`）。
- 导出层**只接收 `&ct_core::Document`**；文件发现、格式探测、口令、解密、加载由 `ct-storage` 与 T3.6 组装层负责。导出函数不读环境变量、不解析上游安装路径、不访问 `~` 或源码树。
- 公开 API 不暴露后端类型（cairo/pango/printpdf 句柄）；后端错误经 `PdfExportError::Renderer` 装箱（§1.6）。

### 1.2 选项类型

```rust
/// PDF 导出选项；默认值对齐上游 headless 自动路径（ct_actions_export.cc:195–256）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdfExportOptions {
    /// 导出整棵树（`None`）或指定节点子树；`roots` 为节点 id 列表。
    /// headless CLI 路径恒为整树（§1.5）；`roots` 为 T3.6/选子树导出预留。
    pub roots: Option<Vec<ct_core::NodeId>>,
    /// `roots` 给定节点时是否连带其后代；`roots=None` 时恒为整树。
    pub include_subnodes: bool,
    /// 节点正文前是否输出节点名标题（上游 `include_node_name`，默认 true）。
    pub include_node_name: bool,
    /// 节点之间强制另起一页（上游 `new_node_page`，默认 false）；
    /// false 时节点间以 3 个换行槽分隔（ct_export2pdf.cc:446–451, 497）。
    pub new_node_page: bool,
    /// 目标 PDF 已存在时：true 覆盖；false 直接报错停止（**不做递增后缀**，§2.3）。
    pub overwrite: bool,
    /// 文档源文件 basename（含扩展名），用于派生 PDF 文件名；不含路径分隔符。
    pub document_basename: String,
}

impl Default for PdfExportOptions {
    // roots: None, include_subnodes: true, include_node_name: true,
    // new_node_page: false, overwrite: false, document_basename: String::new()
}
```

### 1.3 报告类型

```rust
/// 一个已写出的 PDF 产物（相对导出根目录，POSIX `/` 分隔，UTF-8）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdfExportReport {
    /// 相对路径，固定 `<sanitized basename>.pdf`。
    pub rel_path: String,
    /// 文件字节数；落盘后回填。
    pub size: u64,
    /// SHA-256 小写 hex（`sha2` 既有依赖）。
    pub sha256: String,
    /// 总页数（上游 `set_n_pages` 口径，ct_export2pdf.cc:683）。
    pub pages: u32,
    /// 链接注释清单：`(归属节点 id, URI 或内部目标描述串)`；
    /// Web/File/Fold 为可点击 URI；Node 内部锚点为 `n.<node_id>.<anchor>` 描述串；
    /// Unknown 类型不登记（§3.4）。
    pub links: Vec<(ct_core::NodeId, String)>,
    /// 内嵌图片清单：`(归属节点 id, 锚点序号)`；ImagePng/ImageLatex 占位均登记。
    pub images: Vec<(ct_core::NodeId, usize)>,
}
```

### 1.4 导出函数（冻结签名）

```rust
/// 导出 PDF 到 `out_dir`（父目录）。实际落盘文件为 `out_dir/<sanitized basename>.pdf`（§2.3）。
///
/// - `out_dir` 不存在的父级按上游 `g_mkdir_with_parents` 语义逐级创建。
/// - 不 panic；所有失败走 `PdfExportError`（§1.6）。
/// - 可复现性：同一份 `Document` + 同选项 → 字节一致（§4.4）；不含墙钟时间戳、
///   绝对路径、随机数。
pub fn export_pdf(
    document: &ct_core::Document,
    out_dir: impl AsRef<std::path::Path>,
    options: &PdfExportOptions,
) -> Result<PdfExportReport, PdfExportError>
```

- [R] 不提供 HTML 片段式纯渲染函数：上游 PDF 直接由模型槽序列排版，不经 HTML 字符串；T3.4 不复用 `html.rs` 的片段文本（与 html-export.md §7 的复用边界对齐：仅复用 span 映射与链接重写的**规则口径**，实现各自独立）。
- B 可在不改变签名与语义的前提下把 `impl AsRef<Path>` 收窄为 `&Path`；内部分页/排版辅助函数保持私有，不被 harness 或下游跨模块调用。

### 1.5 选项与上游 CLI 的映射

| 上游 CLI（`ct_app.cc` / `ct_actions_export.cc`） | Rust 选项 | 说明 |
| --- | --- | --- |
| `--export_to_pdf_dir <dir>` | 函数入口 `out_dir` | 单 PDF 产物 |
| `--export_overwrite` | `overwrite=true` | 覆盖语义见 §2.3；上游默认 false 且文件已存在时停止 |
| `--node-id <id>` / `--node <name>` | `roots` | headless 自动路径恒为整树；`roots` 预留 T3.6 选子树 |
| （UI 对话框）`new_node_page` | 同名选项 | 默认 false；`index_in_page/single_file/subfolders/exclude_node_id/include_empty_parents` **不被 PDF 导出器消费**（`ct_export2pdf.cc` 无引用），本规格不提供字段 |
| `--password` | 不属于本层 | 由 `ct-storage` 组装层在加载文档时使用；导出函数只见已解密 `Document` |

### 1.6 错误模型

```rust
#[derive(Debug, thiserror::Error)]
pub enum PdfExportError {
    /// 输出路径父级不可创建 / 目标路径存在但不是目录 / 目标 PDF 已存在且 `overwrite=false`（§2.3）。
    #[error("invalid output path: {0}")]
    InvalidOutputPath(String),
    /// 选项非法：`document_basename` 为空或含路径分隔符；`roots` 含树中不存在的节点 id。
    #[error("invalid options: {0}")]
    InvalidOptions(String),
    /// IO 落盘失败（目录创建、文件写、flush、rename）；携带 `std::io::Error`。
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    /// 后端排版/绘制失败（cairo/pango 或纯 Rust 后端内部错误装箱）；不携带后端句柄。
    #[error("renderer: {0}")]
    Renderer(String),
    /// 文档模型存在当前 PDF 后端不支持导出的元素（登记为未实现而非 panic；§5.4）。
    #[error("unsupported: {0}")]
    Unsupported(String),
}
```

- `PdfExportError: Clone + Send + Sync + 'static`；不包装 `dyn Any`；错误信息不含除绝对路径以外的敏感内容。
- 上游对“目标已存在且不覆盖”仅记日志静默停止（`ct_actions_export.cc:247–250`）；Rust 侧收紧为 `InvalidOutputPath`，与 html-export.md KD-20 同一收紧口径。

## 2. 落盘布局与覆盖语义

### 2.1 产物文件

- 目录模式（唯一模式）：`<out_dir>/<sanitized basename>.pdf`；不产出资源子目录、不附带 HTML/清单文件。内嵌图片直接进入 PDF 图片 XObject，不落盘 PNG 副本（与 HTML 导出 `images/` 目录不同）。
- 文件名派生：`<storage file name>` 经 `clean_from_chars_not_for_filename` 消毒后追加 `.pdf`；消毒规则与 html-export.md §2.2 同口径（`/ \ ` → `-`；`* ? : < > | " \n \r` 删除；空格 → `_`；`#` → `~`；Unicode 与 `- ( ) . ,` 保留；142 UTF-16 码元上限保留尾部）。basename 为空 → `InvalidOptions`。

### 2.2 遍历顺序

- 整树：`NodeTree::preorder()` 子节点顺序；节点正文槽序列按 `NodeContent.blocks` → `anchors` 原序。
- 共享节点（clone）：渲染主节点内容；图片/内嵌文件清单归属主节点 id，PDF 内不重复放置。
- 空内容节点：仍输出节点名标题（`include_node_name=true`）与空段落骨架；不省略页面（对齐上游空节点仍入槽序列的行为 [R]）。

### 2.3 覆盖与冲突

1. 落盘文件 = `<out_dir>/<sanitized basename>.pdf`；`<out_dir>` 父级不存在则逐级 `mkdir`。
2. `overwrite=false` 且目标已存在：**报错停止，不产出、不清理**；不尝试 `<stem>002.pdf` 递增后缀（上游 PDF 路径无后缀逻辑，区别于 HTML 导出）。
3. `overwrite=true`：截断重写目标文件；不触碰同目录其他文件。
4. 目标父级分量是已存在普通文件 → `InvalidOutputPath`。

## 3. PDF 渲染语义

### 3.1 页面与排版基础（对齐上游 `CtPrint`）

- 页面：A4 纵向，`595.276 × 841.89 pt`（oracle 实测 `pdfinfo`，spike §1.2）；PDF 版本 1.5 可接受，后端默认即可。
- 字体默认族：富文本/纯文本 `Sans 11`，代码 `Monospace 11`（`ct_const.h:74–77`）；族名经系统 fontconfig 解析，应用层不硬编码字体文件绝对路径。字号/行距由排版后端按 Pango 口径测量：行高取 `LayoutLine` 高度；段落换行按单词/字符混合折行（上游 `WRAP_WORD_CHAR`，`ct_export2pdf.cc:829–833`）。
- 页码：每页底部居中灰色 `n/N`（`0.5 0.5 0.5 rg`），`y = page_height + 17`（`ct_export2pdf.cc:711–719`）；N 为总页数。
- 缩进：span `indent` 以 `INDENT_MARGIN × n` 累加到行首 x（上游 `ct_export2pdf.cc:64, 278–280`）。
- RTL/双向：上游按行探测基础方向并处理行内方向切换（`ct_export2pdf.cc:300–331, 804–823`）；当前 fixtures 触发面有限，§5.4 列 [O]，M3 不要求双向排版逐位对齐。

### 3.2 节点名标题

- `include_node_name=true` 时，节点正文最前插入标题槽：粗体 + 斜体 + `xx-large` 字号，后接两个换行；同时登记内部命名目标 `n.<node_id>`（`ct_export2pdf.cc:506–519`）。
- 标题文本经 XML 转义口径同 html-export.md §4.2；节点名保留 Unicode 原样。

### 3.3 富文本 span 映射（`TextSpan` → PDF 文本槽）

| `SpanStyle` 字段 | PDF 排版口径 |
| --- | --- |
| `weight`（heavy） | 粗体字重 |
| `italic` | 斜体 |
| `underline` | 下划线 |
| `strikethrough` | 删除线 |
| `family=monospace` | 代码族（`Monospace 11`），附带上游 monospace 前景/背景色口径（`ct_export2pdf.cc:261–277`） |
| `scale=sup` | 上标：小字号 + 上升偏移（上游 `size="xx-small" rise="5000"`） |
| `scale=sub` | 下标：小字号 + 下降偏移（`rise="-5000"`） |
| `scale=small` | 小字号 |
| `scale=h1..h6` | 标题字号档位（按 `rtFont` 尺寸 × `scalablesTags` 比例；粗体/斜体/下划线/前景/背景随配置档位，`ct_export2pdf.cc:229–259`） |
| `foreground` | 文本颜色；近白前景按上游 `rgb_to_no_white` 阈值 2.2×max 反转为深色（规则口径同 html-export.md §4.2） |
| `background` | 背景色 |
| `indent` | 行首缩进（§3.1） |
| `link` | 见 §3.4；链接文本叠加蓝色 + 下划线（上游 `fgcolor='blue'` + underline，`ct_export2pdf.cc:378`） |
| `invisible` | 不消费（KD-05/KD-06 口径，不补造层级） |

- 文本内换行按 `\n` 拆槽；连续空行保留到段落末尾规则与 HTML 导出同口径（末尾空行不输出）。
- 不输出 HTML 实体；PDF 文本串按后端编码要求转义（括号、反斜杠、八进制/UTF-8 口径由后端保证）。

### 3.4 链接注释（`LinkTarget` → PDF 动作）

| `LinkTarget` | PDF 注释 | 说明 |
| --- | --- | --- |
| `Webs { url }` | `/A << /S /URI /URI (<escaped url>) >>` | URL 先 XML 转义再入 URI；不补全 scheme；不做额外 percent-encoding（除上游转义规则） |
| `File { path }` | 绝对路径 `file://` + 转义路径；相对路径裸转义 | 〔B 回填，KD-PDF-05〕oracle 实测相对路径不补 `file://`；绝对路径 `filename_to_uri` 后 `'` → `%27`；`\` 在 URI 串内按上游实测保留（spike §1.2 链接真值） |
| `Fold { path }` | 同 `File` | 目录链接同文件链接口径 |
| `Node { node_id, anchor }` | 内部命名目标 / `GoTo` 动作 | 目标存在：`n.<node_id>.<anchor>`（无锚点时 `n.<node_id>`）；目标不存在：降级为纯文本，不生成可点注释 |
| `Unknown(raw)` | 不生成注释 | 文本照常输出（上游 `None` 类型回退纯文本槽，`ct_export2pdf.cc:373–375`） |

- 链接矩形覆盖文本行高（上游 `18 y h w 0.547 re f` 下划线矩形 + 注释 `/Rect`）；注释与文本槽一一对应，报告 `links` 登记可点击项。
- 路径怪例（UNC/Windows 盘符/含 `# & ' %`）按上游转义口径保留；不在导出层做 canonical 目录猜测（html-export.md §4.6 同口径）。

### 3.5 锚定对象

| 锚点类型 | PDF 输出 |
| --- | --- |
| `CodeBox` | 等宽字体排版的带框代码块；框线 + 背景按上游 `_draw_codebox_box/_draw_codebox_code`（`ct_export2pdf.cc:1018–1100+`）；代码块过高时跨页切分（§5.4 [O]）；语法高亮 token 颜色随既有 span，无色 span 输出无色文本（与 HTML 导出 §5.4 同一已知位图差异） |
| `TableHeavy` / `TableLight` | 网格表格：XML 末行为表头（上游 `write_strings_matrix`，与 HTML 导出同口径），其余单元格按原序；边框线 + 单元格文本（上游 `_draw_table_grid/_draw_table_text`）；超宽/超高表格跨页切分（§5.4 [O]） |
| `ImagePng` | 图片 XObject：`png` 原始字节解码后按可用宽/高等比缩放，超出页面宽度/高度时缩放到页内（上游 `_process_pango_image`，`ct_export2pdf.cc:910–1016`）；RGBA 透明通道合成到白底；报告 `images` 登记 |
| `ImageAnchor` | 命名目标锚点（`n.<node_id>.<anchor_name>`），不输出可见字形；占位空格口径同上游 `<sup> </sup>` |
| `ImageLatex` | 占位位图（复用 `crates/ct-export/assets/tex_placeholder.png`，与 T3.3 同一资产）；LaTeX 源码不执行、不写临时文件、不调 `latex`/`dvipng` 子进程 |
| `ImageEmbFile` | 标签行：粗体小字号文件名；**blob 不进入 PDF**；文件名消毒口径同 §2.1 | 〔B 回填，KD-PDF-04〕oracle 实测标签不挂 `File` 链接注释；上游另绘制内置附件人形/文档图标占位，本实现未绘图标（§5.4） |

- 锚点相对顺序 = `NodeContent.anchors` 顺序；占位 offset 不进入 PDF 文本。
- 图片缩放记录：缩放到页内时上游置 `any_image_resized` 警告（`ct_export2pdf.cc:684–687`）；Rust 侧不弹警告对话框，是否在报告/日志登记缩放图片留 B 实现约定 [R]。

## 4. 规范化比对口径与 oracle 矩阵

### 4.1 比对分层（不做逐像素比对）

1. **结构层**：PDF 可打开（`%%EOF` 存在、pypdf/poppler 解析 0 致命错误）；页数、链接注释数、图片 XObject 数与 oracle 矩阵一致。
2. **文本层**：`pdftotext -layout` 抽取文本的字符集合与 `Document.plain_text()` 逐字符一致（含换行、空白、Unicode）；标题/代码/表格文本不丢失。
3. **链接层**：可点击注释的 URI/内部目标与 §3.4 规则一致；`test_pdf_unicode_link.ctd` 的 4 条 File 链接转义串对齐上游真值（spike §1.2 / `tests_exports.cpp:152–163`）。
4. **图片层**：内嵌图片 XObject 数量与 `ImagePng` 数一致；像素尺寸/缩放比例不做字节级比对。

### 4.2 归一化规则

- 不比对：坐标、行距、字号像素级、颜色微差、字体子集名、压缩级别、注释 `/BS` 边框细节。
- 不进入比对：上游日志临时路径、时间戳、pid；Rust 产物不含墙钟时间戳与源文档绝对路径（§4.4）。
- 已知允许差异（§6）单独列清单，不在 diff 中静默忽略。

### 4.3 oracle 矩阵（实测基线，2026-12-27，`/tmp/ct-t34-oracle/`）

| Fixture | 页数 | 字节 | 链接注释 | 图片 XObject | 备注 |
| --- | --- | --- | --- | --- | --- |
| `test_документ.ctb` | 3 | 56 491 | 10 | 6 | ctb/ctd/ctx/ctz/目录五份产物字节一致 |
| `test_документ.ctd` | 3 | 56 491 | 10 | 6 | 同上 |
| `test_документ.ctx` | 3 | 56 491 | 10 | 6 | 口令 `7zr` |
| `test_документ.ctz` | 3 | 56 491 | 10 | 6 | 口令 `7zr` |
| `test_папка` | 3 | 56 491 | 10 | 6 | 多文件目录 |
| `mimetype_ctb.ctb` | 2 | 38 144 | 5 | 2 | 无 LaTeX 图 |
| `MULTI_NODE_TEST_FIXTURE.ctd` | 37 | 68 307 | 3 | 2 | 30 分页节点 + 两组父节点 + Unicode 文件名 |
| `test_pdf_unicode_link.ctd` | 1 | 9 251 | 4 | 0 | `file://` 链接 Unicode/空格/特殊字符 |
| `7zr.ctz` | 1 | 5 835 | 0 | 0 | 口令 `7zr`；纯文本节点 |

- 上游字体基线（`pdffonts`）：WQY Zen Hei（CJK/西里尔 CID TrueType Identity-H）、DejaVu Sans Mono（代码）、CairoFont 回退；全部 `emb=yes sub=yes uni=yes`。Rust 侧字体族/子集由后端决定，不要求字体名一致，只要求抽取文本可还原。
- 上游测试硬约束（`tests_exports.cpp:149–154`）：PDF 非空；解压内容流后不含 `non_supported_encoding`；Rust 产物同口径自检。

### 4.4 可复现性

- 同一份 `Document` + 同选项 → 报告 `sha256`、页数、链接/图片清单一致；不依赖墙钟时间、随机数、目录 inode、绝对路径。
- PDF 元数据：不写入当前时间 `/CreationDate`/`/ModDate`（或写固定值 [R]）；`Producer` 不冒充上游 `cairo 1.16.0`。
- 资源写出顺序不影响产物字节；图片/字体子集按文档字形集合确定性裁剪。

### 4.5 验收对照命令（B 实现后）

```bash
export PATH="$HOME/.cargo/bin:$PATH" CARGO_NET_OFFLINE=true
cargo test -p ct-export --offline --locked
cargo test --workspace --offline --locked
bash scripts/check.sh
# 产物结构核对（harness 或人工）
pdfinfo  <out>/<stem>.pdf
pdffonts <out>/<stem>.pdf
pdftotext -layout <out>/<stem>.pdf -
```

## 5. 已知差异、未实现与安全边界

### 5.1 已登记上游行为（接受，不放宽模型）

- KD-04 落盘消毒口径沿用于内嵌文件名/节点名；PDF 不落盘内嵌文件 blob，无目录穿越面，但标签链接文件名仍须消毒。
- KD-05/KD-06：`invisible`/double underline 折叠层级在 core v1.0 不可表达；PDF 按既有 bool 语义输出，不补造层级。
- 上游“目标已存在且不覆盖”静默停止；Rust 收紧为 `InvalidOutputPath`（§1.6，登记口径同 KD-20）。

### 5.2 路径与文件安全

- PDF 内不拼接用户可控路径到磁盘文件；图片 blob 仅进入内存后端与 PDF 流。
- 不读取源文档目录之外的字体/图片资源；字体族名经 fontconfig 解析，不接受上游配置里的绝对字体文件路径直接 open（[R]，B 阶段核对）。

### 5.3 LaTeX 图片（M3 不实现完整栅格化）

- 不调子进程；`ImageLatex` 输出占位位图（T3.3 同资产）；LaTeX 源码进入报告/alt 口径，不执行。完整 LaTeX 栅格化随后续任务另立，本任务不引入 `latex`/`dvipng` 依赖。

### 5.4 未实现 / [O] 待复核项

> B 阶段回填（2026-12-27，T3.4 实现后复核）：标注实现现状；未触发/未对齐项保留为后续任务待办，不在代码中静默放宽口径。

- **RTL/双向段落**：上游行内方向切换算法（`ct_export2pdf.cc:300–331, 804–823`）；当前 fixtures 未触发，B 阶段按 LTR 单向排版，未实现方向探测/行内切换；触发 fixture 到位后补测（KD-PDF-03）。
- **代码框/表格跨页切分**：上游 `_codebox_split_content`/`_table_split_content` 按页面高度二分切分；B 阶段实现为代码框逐行、表格逐行 `reserve` 换页继续，单行/单元格文本不丢；**未实现行内/单元格内二分切分**，超高行整体跳到下一页（KD-PDF-02）。
- **嵌套列表**：列表层级缩进/序号还原依赖 markup 既有结构；本轮 fixtures 未触发嵌套列表，按普通文本行输出（同 html-export.md §4.3 [O]）。
- **书签**：上游 PDF 不渲染书签面板（`ct_export2pdf.cc` 无大纲写入）；B 阶段不生成 PDF 大纲，与上游一致。
- **代码型节点语法高亮**：无色 span 输出无色文本，位图差异登记为已知项（同 KD-05/06 口径），不阻止文本/链接/图片结构对齐。
- **内嵌文件附件图标**：上游为每个 `ImageEmbFile` 绘制内置附件人形/文档图标占位；B 阶段仅输出消毒后的文件名标签行，未绘制图标（图标资产缺失，KD-PDF-04）。标签不挂 File 链接注释、blob 不入 PDF 与 oracle 实测一致（KD-PDF-04 仅指图标缺失）。
- **File/Fold 相对路径 URI**：上游 oracle 实测相对路径不补 `file://` 前缀；实现按绝对路径（`/` 开头）补 `file://`、相对路径裸转义（KD-PDF-05）。spec §3.4 早期措辞“`file://` + 转义路径”按 oracle 真值回填。

### 5.5 错误与边界

- 输出目录不可写、磁盘满、部分写出失败：`Io` 错误上抛；已写出的半成品 PDF 不自动回滚清理（与上游事务口径对齐 [R]）；`overwrite` 截断失败保留原文件并上抛。
- 超大文档：逐槽流式排版，不把整份文档聚合为单个中间串；后端内存上限由 B 实现约定。
- 后端不可用（系统库缺失/后端初始化失败）：`Renderer` 错误上抛，不 panic、不回退到“无字体空 PDF”。

### 5.6 依赖与写域边界

- 本任务不擅自新增 Cargo 依赖；PDF 后端候选（P1 cairo-rs/pango/pangocairo 或 P2 printpdf）按 spike §5 提报，AH 批准后由 B 阶段写入 `Cargo.toml`/`Cargo.lock`，C2 复核许可证。
- 写域：`crates/ct-export/src/pdf*.rs`、`crates/ct-export/assets/**`（复用占位资产，必要时新增 PDF 专用资源）、`crates/ct-export/src/lib.rs`（仅 `pub mod pdf;`）、本规格、任务卡、handoff/报告。
- 禁止：改 `html*.rs`、`txt*.rs`、`ct-core/**`、`ct-format/**`、`ct-storage/**`、fixtures、`scripts/**`、`status.json`、`known-diffs.md`、其他任务写域；不引入 `unsafe`；不新增未提报三方依赖；运行时不读 `out/`、上游源码树或 `/home` 外部路径。

## 6. 下游复用约束

- T3.6（CLI）：复用 `export_pdf` + `PdfExportOptions`；`--node`/`--node-id` → `roots`；`--export_overwrite` → `overwrite`；退出码与选项矩阵由 T3.6 对齐 `ct_app.cc`。
- 测试/harness（ct-testkit）：消费 `PdfExportReport` 的 `rel_path/size/sha256/pages/links/images` 做结构与清单校验；不依赖 `pdf.rs` 内部私有函数。
- T4.3（只读渲染）与本任务各自独立排版；不反向依赖 `ct-editor`/`ct-ui`。

## 7. P2 实施补充（2026-12-27 AH 选定 `printpdf 0.14.0`）

> 本节为 v1.1 对前述 v1.0 条款的**路线补充与覆盖**；与前述条款冲突处以本节为准。

### 7.1 后端与依赖基线

- 后端：**P2 `printpdf 0.14.0`**（纯 Rust，许可证 `MIT AND BSD-3-Clause`；`default-features = false, features = ["png"]`，不启用默认 `html` / `text_layout` / `rust-fontconfig` / GTK/Pango 绑定）。
- `Cargo.toml` 在工作区基线将 `printpdf = "=0.14.0"` 移入 `[workspace.dependencies]`，`ct-export` 增加 `printpdf = { workspace = true }`；`Cargo.lock` 由 `cargo fetch` 生成并锁定；B 阶段不得再改 Cargo 文件。
- 许可证/传递依赖由 C2 独立复核（R7）；A0 预置后 C 需核对 `Cargo.lock`、无 `unsafe`、无新系统绑定。

### 7.2 字体策略（纯 Rust 无 fontconfig）

- 运行时从系统字体目录按固定候选顺序发现字体文件（仅 `/usr/share/fonts` 等系统目录，不读 `/home`、`out/`、源码树）：
  - CJK/正文：`/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc`（优先，face 0）→ `/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc`（face 0）→ 不存在时回退 PDF 内置 Helvetica（仅拉丁/ASCII 可抽取，CJK 不保证）；
  - 等宽/代码：`/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf` → `/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf`。
- 字体通过 `printpdf::ParsedFont::from_bytes(bytes, face_index, &mut warnings)` 加载并 `PdfDocument::add_font` 注册；`PdfSaveOptions::subset_fonts = true`（子集嵌入，保持 ToUnicode 可抽取）。字体解析失败/缺失按 `PdfExportError::Renderer` 上抛，不 panic；允许在测试/文档中记录实际回退字体名。
  - **B 阶段回填（2026-12-27）**：子集化依赖 printpdf `text_layout` 特性（本基线仅启用 `png`，未启用 `text_layout`）；未启用该特性时 `ParsedFont` 无法 subset，故实现置 `subset_fonts = false`，整字体嵌入（KD-PDF-06）。产物体积偏大（CJK/等宽整字体入流），但 ToUnicode 可抽取、文本不丢；如需瘦身，后续再评估启用 `text_layout` 特性或换子集方案。
- 加粗/斜体/下划线/删除线：printpdf 无 Pango attribute 栈；实现用显式字体变体（若候选粗体/斜体字体存在则加载，否则用字号/颜色/绘制线模拟，文本抽取不丢失），`underline`/`strikethrough` 可用绘制线或能保证语义的等价方式；不要求视觉与上游逐像素一致。
  - **B 阶段回填（2026-12-27）**：本机候选环境无可用粗/斜 CJK 字体，printpdf Op 亦未暴露文本描边/合成粗体；`weight=heavy`/`italic` 回退常规正文字体，节点标题为 19pt 常规字重（OBS-3）。`underline`/`strikethrough` 与链接文本蓝色下划线用绘制线实现；文本抽取不丢。
- 字号：正文 11 pt，代码 11 pt；行高/换行由实现基于字形度量或固定 1.35×字号布局，允许与上游行距不同但不得丢字、截断文本；标题/缩放档位按 §3.3 口径。

### 7.3 `printpdf` 排版/对象映射

- 页面：`PdfPage::new(Mm(210.0), Mm(297.0), ops)`（A4 纵向 595.276×841.89 pt）；分页由导出器按可用页面高度（扣除页边距/页脚）在布局阶段切页，文本/代码框/表格/图片不跨越页边界时截断文本。
- 文本：`Op::StartTextSection` / `Op::SetTextCursor` / `Op::SetFont` / `Op::ShowText { items: vec![TextItem::Text(...)] }` / `Op::AddLineBreak` / `Op::EndTextSection`；每行/每页独立设置绝对坐标（top-left 模型转 PDF bottom-left）。
- 链接注释：用 `Op::LinkAnnotation { link: LinkAnnotation::new(rect, action) }`；`Webs`/`File`/`Fold` 用 URI Action（`Actions::uri(...)` 或 printpdf 等价 API），`Node` 目标用内部 GoTo 目标/命名目标（有目标则生成；目标缺失降级纯文本）；`LinkAnnotation` API 以 crate 实际导出为准，验收不绑定内部 Op 细节，以生成 PDF 中 `/URI`/链接注释数量与目标串为准。
- 图片：`RawImage::decode_from_bytes(png_bytes, &mut warnings)` → `doc.add_image(&image)` → `Op::UseXobject`（等比缩放；RGBA 透明通道合成白底由 `RawImage`/实现处理，若 printpdf 不直接支持则按白底 RGB 预处理）；`ImagePng` 全部登记 `images` 报告；`ImageLatex` 复用 `tex_placeholder.png` 同样走图片 XObject。
- 代码框/表格：按 §3.5 语义绘制（`Op::DrawRectangle`/线段 + 等宽/正文字体文本）；超页时按可用高度切页并继续，保证文本不丢失；表格表头/网格可简化但文本与行列顺序必须保持。
- 颜色：`Color::Rgb(Rgb::new(r,g,b,None))`；背景可用矩形填充；近白反色/链接蓝下划等规则沿用 §3.3/§3.4。
- 页码：每页底部居中 `n/N`（灰色）用正文小字号绘制，不影响 `pdftotext` 主文本抽取集合的比对口径（比对时可按页脚 `n/N` 归一化；正文抽取不得缺失）。

### 7.4 P2 验收口径调整（不改 §4.1 的验收层级）

- 结构层：页数/链接注释/图片 XObject 与 oracle 矩阵对比时，允许因打印后端分页/布局差异产生页数差异（需在报告中逐 fixture 给出差异说明与文本/链接/图片完整性证据）；`test_pdf_unicode_link.ctd` 必须 1 页且 4 条 `/URI` 链接对齐上游真值；`%%EOF` 存在、poppler/pypdf 解析无致命错误。
- 文本层：`pdftotext -layout` 抽取字符集合必须覆盖 `Document.plain_text()` 所有非空白字符（标题/代码/表格文本不丢失）；由于 printpdf 字体/空白度量的差异，允许行内空白/换行与上游不同（登记 KD-PDF-01），不允许字符缺失/乱码/`non_supported_encoding`。
- 链接层：4 条 File 链接 URI 真值对齐；`Webs`/`Node` 语义与 §3.4 一致；链接注释总数在报告中与 oracle 差异说明。
- 图片层：`images` 报告数量与实际 XObject 数量一致；`ImagePng`/`ImageLatex` 不丢图；像素级/编码字节不比对。
- 可复现性：同 Document+选项两次导出 SHA-256 一致（`printpdf` 不写墙钟时间，元数据固定为常量；若后端默认写 Producer 固定字符串，需在实现中锁定）。

### 7.5 写域与交付补充

- B 允许修改：`crates/ct-export/src/pdf*.rs`（可拆 `pdf/` 模块）、`crates/ct-export/src/lib.rs`（仅追加 `pub mod pdf;`）、本规格 `[O]` 回填、任务卡、handoff/报告。不得改 `Cargo.toml`/`Cargo.lock`（A0 已预置）、`html*.rs`/`txt*.rs`、其他 crate、fixtures、scripts、status.json、known-diffs.md。
- B 报告需给出：printpdf 实际字体文件/face、每个 fixture 的页数/链接/图片/文本覆盖结果、与 oracle 的已知差异（KD-PDF-01 等建议）、`pdftotext`/`pdfinfo`/`pdffonts`/pypdf 命令输出摘要。

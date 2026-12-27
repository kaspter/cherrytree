# HTML 导出规格（T3.3，v1.0，A 阶段冻结）

> 状态：**spec v1.0（A 阶段定稿，供 B 实现 / C 独立审查）**。写域：本文件；B 阶段代码写域见任务卡 `docs/rust/plan/tasks/T3.3.md`。
> 上游基线：`giuspen/cherrytree` `master @ 1d4923ea`（与 `docs/rust/oracle.md` §0 同一基线）。核心模型字段以 `docs/rust/spec/core-model.md` v1.0 为准；富文本 token / `LinkTarget` 结构化链接以 `docs/rust/spec/richtext-markup.md` v1.0 为准；存储读取由 `ct-storage` 完成，本规格只消费 `ct_core::Document`；已知差异口径见 `docs/rust/spec/known-diffs.md`。
> 本文件只冻结 **HTML 导出契约**（公开 API、目录/单文件布局、资源清单、渲染语义、规范化比对口径、oracle 矩阵、错误与安全边界）；不实现产品代码，不改 Cargo、fixtures、scripts、status.json、known-diffs。

## 0. 范围、证据等级与复现命令

### 0.1 范围

- 输入：已加载的 `ct_core::Document`（树、节点元数据、`NodeContent{blocks, anchors}`、书签），外加文档源文件 basename（用于 `<title>` 与导出目录名）与导出选项。
- 输出：两种模式之一——
  1. **目录模式**（对齐上游 `--export_to_html_dir`）：一个 `<basename>_HTML/` 目录，`index.html` + 每节点一个 HTML 文件 + 资源子目录；
  2. **单文件模式**（对齐上游 `--export_single_file`）：同一目录内仅一个 `index.html`，全部节点内联；资源文件仍以同级目录写出（**不做 base64 内联**，见 §3）。
- 不做：`.txt`/`.pdf`/打印（T3.2/T3.4）；CLI 选项解析与退出码（T3.6）；文档加载/解密（`ct-storage` + T3.6 组装层）；LaTeX 栅格化管线（见 §6.3）；不引入 `unsafe`；不引入 baseline 之外三方依赖。

### 0.2 证据等级

| 标记 | 含义 |
| --- | --- |
| [S] | 上游源码：`src/ct/ct_export2html.cc/.h`、`src/ct/ct_actions_export.cc`、`src/ct/ct_app.cc`、`src/ct/ct_types.h`（`CtExportOptions`/`CtExporting`）、`src/ct/ct_misc_utils.cc`（`get_node_hierarchical_name`、`clean_from_chars_not_for_filename`、`xml_escape`、`rgb_to_no_white`）、`src/ct/ct_const.h`（`MAX_FILE_NAME_LEN`、token 表）、`src/ct/ct_image.cc`（LaTeX 回退）、`tests/tests_exports.cpp` |
| [H] | 既有规格：core-model / richtext-markup / canonical-dump / known-diffs / oracle.md / acceptance.md |
| [T] | oracle 实测：`crates/ct-testkit/fixtures/` 下 9 个可加载 fixtures，经 `scripts/oracle/cherrytree.sh` 跑目录/单文件两种模式（§5.3 矩阵）；上游静态资源 `data/styles4.css`、`data/script3.js`、`icons/ct_home.svg` 与导出产物逐字节比对 |
| [O] | 未在上游源码或本次 oracle 实测中完全确认，需 B/C 复核后回填；不据此放宽 §5 比对口径 |
| [R] | 由规格推理或实现约定，尚无独立运行期证据 |

### 0.3 复现命令（仓库根目录；输出只写 `/tmp`，fixtures 只读）

```bash
export PATH="$HOME/.cargo/bin:$PATH" CARGO_NET_OFFLINE=true
# 上游源码（out/ 为 gitignored 抽取目录，不在仓库提交面）
git show master:src/ct/ct_export2html.cc | sed -n '1,260p'    # 目录准备 / index / 节点页头
git show master:src/ct/ct_export2html.cc | sed -n '260,560p'   # 树导航 / 富文本 / 锚点
git show master:src/ct/ct_export2html.cc | sed -n '560,1035p'  # 表格 / 代码框 / 链接 / 文件名
# oracle 实测（基线二进制见 oracle.md §2；本次结果落在 /tmp/ct-t33-oracle/）
bash scripts/oracle/cherrytree.sh <fixture> --export_to_html_dir /tmp/ct-t33-oracle/out-multi/<fixture>
bash scripts/oracle/cherrytree.sh <fixture> --export_to_html_dir /tmp/ct-t33-oracle/out-single/<fixture> --export_single_file
# 静态资源字节比对
sha256sum out/oracle-src/data/styles4.css out/oracle-src/data/script3.js out/oracle-src/icons/ct_home.svg
```

### 0.4 既有实现现状

- `crates/ct-export/src/lib.rs` 仅骨架（空）；`crates/ct-export/Cargo.toml` 已预置 `base64 / ct-core / ct-format / ct-storage / quick-xml / sha2 / thiserror` + dev `tempfile`，**本任务不新增依赖**（§6.6）。
- `ct-format` 提供 `LinkTarget::parse`（`Webs/Node/File/Fold/Unknown`）；`ct-core` 提供 `Document/NodeTree/NodeEntry/NodeContent/Block/TextSpan/AnchorKind`。
- T3.2（TXT）与本任务并行，两者都只允许在 `ct-export/src/lib.rs` 各加一行 `pub mod`；A0 合并时保留双方（§7 任务卡）。

## 1. 公开 API

### 1.1 模块与导出边界

- B 在 `crates/ct-export/src/` 新增 `html.rs`（必要时拆分 `html/mod.rs`、`html/assets.rs`、`html/names.rs`）；`lib.rs` 仅追加 `pub mod html;`（与 T3.2 共存）。
- 导出层**只接收 `&ct_core::Document`**；文件发现、格式探测、口令、解密、加载由 `ct-storage` 与 T3.6 组装层负责。导出函数不读环境变量、不解析上游安装路径、不访问 `~` 或源码树。

### 1.2 选项类型

```rust
/// HTML 导出选项；字段默认值对齐上游 headless 自动路径（ct_actions_export.cc:369–378）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HtmlExportOptions {
    /// 导出整棵树（`None`）或指定子树；`roots` 为节点 id 列表。
    /// `include_subnodes=false` 时只导出根节点本身。CLI 头less 路径恒为整树（§1.5）。
    pub roots: Option<Vec<ct_core::NodeId>>,
    pub include_subnodes: bool,
    /// 目录模式：每节点页是否输出 `<h1 class='title …'>` 标题（上游 `include_node_name`，默认 true）。
    pub include_node_name: bool,
    /// 目录模式：index 页使用左右双栏 + iframe（上游 `index_in_page`，默认 true）。
    /// false 时节点页顶部输出回首页链接 + `images/home.svg`（§2.5）。
    pub index_in_page: bool,
    /// 单文件模式（上游 `--export_single_file`）。
    pub single_file: bool,
    /// 输出目录已存在时：true 先清空该导出目录再重建；false 自动递增 `002/003…` 后缀（§2.3）。
    pub overwrite: bool,
    /// 文档源文件 basename（含扩展名），写入 `<title>` 与导出目录名；不含路径分隔符。
    pub document_basename: String,
}

impl Default for HtmlExportOptions {
    // roots: None, include_subnodes: true, include_node_name: true,
    // index_in_page: true, single_file: false, overwrite: false,
    // document_basename: String::new()
}
```

### 1.3 报告 / 资源清单

```rust
/// 一个已写出的导出产物（相对导出根目录，POSIX `/` 分隔，UTF-8）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportedFile {
    /// 相对路径，如 `b--c_3.html`、`images/5-1.png`、`EmbeddedFiles/5-йцукенгшщз.txt`、`res/styles4.css`。
    pub rel_path: String,
    /// 文件字节数；静态资源与资源文件均落盘后回填。
    pub size: u64,
    /// SHA-256 小写 hex（`sha2` 既有依赖）；空字节也计算。
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HtmlExportReport {
    /// 全部写出文件，按 rel_path 字典序排序；目录模式含 `index.html` 与各节点页，单文件模式仅 `index.html`。
    pub files: Vec<ExportedFile>,
    /// 节点页文件名表（目录模式）：`(node_id, 相对 html 路径)`，供链接重写与 T3.6/测试使用。
    pub node_pages: Vec<(ct_core::NodeId, String)>,
    /// 内嵌图片清单（`images/<id>-<n>.png` 与来源节点 id / 序号）。
    pub images: Vec<(ct_core::NodeId, String)>,
    /// 内嵌文件清单（`EmbeddedFiles/<id>-<filename>`）。
    pub embedded_files: Vec<(ct_core::NodeId, String)>,
}
```

### 1.4 导出函数（冻结签名）

```rust
/// 导出 HTML 到 `out_dir`（父目录）。实际落盘根目录为 `out_dir/<basename>_HTML/`（§2.2）。
///
/// - `out_dir` 不存在的父级按上游 `g_mkdir_with_parents` 语义逐级创建。
/// - 不 panic；所有失败走 `HtmlExportError`（§1.6）。
/// - 可复现性：输出不含时间戳、绝对路径、随机数；同一份 `Document` + 同选项 → 字节一致（§5.4）。
pub fn export_html_dir(
    document: &ct_core::Document,
    out_dir: impl AsRef<std::path::Path>,
    options: &HtmlExportOptions,
) -> Result<HtmlExportReport, HtmlExportError>

/// 纯渲染函数（无 IO、无随机）：把单节点内容渲染成节点页 `<div class='page'>…</div>` 内部片段。
/// 供目录模式、单文件模式与 T3.4/PDF 复用；`single_file` 控制锚点与链接重写（§4.6）。
pub fn render_node_page(
    document: &ct_core::Document,
    node_id: ct_core::NodeId,
    options: &HtmlExportOptions,
) -> String

/// 纯渲染函数：目录模式 index 页（双栏树导航）。
pub fn render_index_page(
    document: &ct_core::Document,
    options: &HtmlExportOptions,
    page_map: &[(ct_core::NodeId, String)],
) -> String
```

> [R] 函数命名/参数以源码行为冻结；B 可在不改变签名与语义的前提下把 `impl AsRef<Path>` 收窄为 `&Path`。T3.4/T3.6 只能依赖 §1.2–1.4 的公开入口与纯渲染函数，不得反向依赖 `html.rs` 内部模块。

### 1.5 选项与上游 CLI 的映射

| 上游 CLI（`ct_app.cc` / `ct_actions_export.cc`） | Rust 选项 | 说明 |
| --- | --- | --- |
| `--export_to_html_dir <dir>` | 函数入口；`single_file=false` | 目录模式 |
| `--export_single_file` | `single_file=true` | 单文件模式；与目录模式共用同一 `export_html_dir` |
| `--export_overwrite` | `overwrite=true` | 覆盖语义见 §2.3 |
| `--node-id <id>` / `--node <name>` | `roots` | 头less CLI 路径上游恒为整树（`auto_path` 非空 → `ALL_TREE`）；`roots` 仅为后续 T3.6/选子树导出预留，M3 验收口径为整树 |
| （UI 对话框）`include_node_name` / `index_in_page` | 同名选项 | headless 默认 true；上游 `new_node_page`/`subfolders`/`exclude_node_id`/`include_empty_parents` **不被 HTML 导出器消费**（`ct_export2html.cc` 无引用），本规格不提供对应字段 |

### 1.6 错误模型

```rust
#[derive(Debug, thiserror::Error)]
pub enum HtmlExportError {
    /// 输出路径父级不可创建 / 目标路径存在但不是目录（§2.3）。
    #[error("invalid output path: {0}")]
    InvalidOutputPath(String),
    /// 选项非法：`document_basename` 为空或含路径分隔符；`roots` 含树中不存在的节点 id。
    #[error("invalid options: {0}")]
    InvalidOptions(String),
    /// IO 落盘失败（目录创建、文件写、flush、rename）；携带 `std::io::Error`。
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    /// 文档模型不支持导出（如锚点类型在 M3 无渲染实现；§6.3 登记为未实现而非 panic）。
    #[error("unsupported: {0}")]
    Unsupported(String),
}
```

- `HtmlExportError: Clone + Send + Sync + 'static`；不包装 `dyn Any`；错误信息不含绝对路径以外的敏感内容。
- 上游对“目标父级是已存在普通文件”不报错、静默不产出（实测 `out/edge`）；Rust 侧收紧为 `InvalidOutputPath`（§6.5），差异登记 KD-20。

## 2. 目录模式布局（`single_file=false`）

### 2.1 顶层结构

实测目录（`test_документ.ctb`，17 个文件）：

```
<basename>_HTML/
├── index.html                        # 双栏树导航（§2.5）
├── йцукенгшщз_1.html                # 每节点一个 HTML（§2.2 命名）
├── b_2.html
├── b--c_3.html
├── b--sh_6.html
├── b--sh--html_8.html
├── b--sh--xml_9.html
├── b--py_7.html
├── d_4.html
├── e_5.html
├── e_10.html
├── images/
│   ├── 5-1.png                       # 内嵌图片（§2.4）
│   ├── 5-2.png                       # LaTeX 回退占位（§6.3）
│   └── home.svg                      # 仅目录模式复制（§2.6）
├── EmbeddedFiles/
│   └── 5-йцукенгшщз.txt              # 内嵌文件（§2.4）
└── res/
    ├── styles4.css                    # 静态资源（§2.6）
    └── script3.js                    # 静态资源（§2.6）
```

- 资源子目录**按需创建**：无图片则不建 `images/`，无内嵌文件则不建 `EmbeddedFiles/`（实测 `7zr.ctz`、`test_pdf_unicode_link.ctd` 无 `EmbeddedFiles/`）。
- 目录内文件顺序无关；报告按 rel_path 字典序返回。

### 2.2 节点 HTML 文件名规则

规则（`ct_misc_utils.cc::get_node_hierarchical_name` + `clean_from_chars_not_for_filename`，`ct_export2html.cc:1030–1035`）：

1. 层级名 = 从根到叶子的祖先名以 `--` 连接，叶子名在末位；节点名先 `trim`。
2. 追加 `_<node_id>`（十进制）与扩展名 `.html`。
3. 文件名消毒（整串作用于连接后的层级名）：
   - `/`、`\`、`` ` `` → `-`；
   - `* ? : < > | " \n \r` → 删除；
   - 空格 → `_`；
   - 首尾空白 trim；
   - `#` → `~`（在消毒之后替换）；
   - 其余字符（含 Unicode、`-`、`(`、`)`、`'`、`.`、`,`）保留；
   - 长度上限 `MAX_FILE_NAME_LEN = 142`（UTF-16 码元），超长时**保留尾部**（叶子名 + 节点 id + `.html` 优先存活）。
4. 重名消歧由 `_<node_id>` 后缀承担（同名节点 `e` → `e_5.html`、`e_10.html`）；不做全局哈希去重。
- 节点 id 取 `NodeId` 十进制；共享节点（clone）的页面文件名按其自身树位置与自身 id 生成，但其资源引用回指主节点前缀（§4.5）。

### 2.3 目录创建与覆盖行为

`fs::prepare_export_folder`（`ct_filesystem.cc`）语义，实测 `/tmp/ct-t33-oracle/overwrite`：

1. 实际落盘根 = `<out_dir>/<sanitized basename>_HTML/`；`<out_dir>` 父级不存在则逐级 `mkdir`。
2. `overwrite=false` 且落盘根已存在：尝试 `_HTML002`、`_HTML003`… 直到找到空闲目录；已存在的目录内容**不删除**。
3. `overwrite=true`：先 `remove_all(落盘根)` 再重建；`_HTML002` 等历史后缀目录不被触碰。
4. `overwrite=false` 且落盘根不存在：直接创建。
5. 文档 basename 本身经消毒； basename 为空 → `InvalidOptions`。

### 2.4 资源命名与复制

| 类型 | 目录 | 命名 | 字节来源 |
| --- | --- | --- | --- |
| 内嵌 PNG（`ImagePng`） | `images/` | `<node_id>-<n>.png`，`n` 从 1 起、按节点内锚点出现顺序编号 | `ImagePng.png` 原始字节，原样落盘（不重编码、不转格式） |
| LaTeX（`ImageLatex`） | `images/` | `<node_id>-<n>.png` | M3 为回退占位 PNG（§6.3）；不上游 subprocess 调 `latex`/`dvipng` |
| 内嵌文件（`ImageEmbFile`） | `EmbeddedFiles/` | `<node_id>-<sanitized filename>` | `EmbeddedFile.blob` 原始字节原样落盘；文件名消毒规则同 §2.2（KD-04：落盘层必须做 basename 消毒，禁止 `../`/绝对路径/symlink 穿越） |
| 锚点图标（`ImageAnchor`） | 无文件 | 仅 `<a name="…">` 锚点，不复制资源 | — |

- 图片序号 `n` **每节点独立计数**；共享节点复用主节点已写出的资源文件名（实测 `e_10.html` 引用 `images/5-1.png`、`5-2.png`，与主节点 `e_5.html` 相同，目录内不重复落盘第二份）。
- 同节点多幅图片按锚点在 `anchors` 中的顺序编号；跨节点资源不做内容哈希去重（上游亦无去重）。

### 2.5 index 页（双栏）

`index_in_page=true`（默认）时 `index.html` 结构（实测 `out-multi/test_документ.ctb/index.html`）：

- `<head>`：`<meta http-equiv="content-type" content="text/html; charset=utf-8">`、`<title><basename></title>`、`<meta name="generator" content="CherryTree">`、`<link rel="stylesheet" href="res/styles4.css" type="text/css" />`。
- `<body>`：`<div class='two-panels'>` → 左 `<div class='tree-panel'><div class='tree'>`（导航树），右 `<div class='page-panel'><iframe src='' id='page_frame'></iframe></div></div>`；尾部 `<script src='res/script3.js'></script>`。
- 导航树顶部：`<p><strong>Index</strong></br><button onclick='expandAllSubtrees()'>Expand All</button> <button onclick='collapseAllSubtrees()'>Collapse All</button></p>`。
- 节点链接：叶子 `<li class='leaf'>`，非叶子 `<li>` + `<button onclick='toggleSubTree(this)'>-</button>`；链接 `<a href='#' onclick="changeFrame('<html 文件名>')">节点名</a>`；子树 `<ul class='subtree'>`，根层 `<ul class='outermost'>`。
- 树遍历顺序 = `NodeTree::preorder()` 的子节点顺序；只读/自定义图标不影响树 HTML。
- `index_in_page=false`：节点页顶部输出 `<p align="center"><img src="images/home.svg" height="22" width="22"> <a href="index.html">Index</a></p>`（图片与链接为兄弟节点，图片不被 `<a>` 包裹）；index 页不挂 iframe。**[B 回填]** 分支已按源码 `ct_export2html.cc:151–153` 实现并由合成 doc 单测覆盖；本次 fixtures 未触发。

### 2.6 静态资源清单

| 落盘路径 | 上游来源 | 字节处理 | 备注 |
| --- | --- | --- | --- |
| `res/styles4.css` | `data/styles4.css`（4654 B） | 逐字节复制 | 内含 Google Fonts `@import url(https://fonts.googleapis.com/...)`；运行时联网取字体，不本地化、不内联 |
| `res/script3.js` | `data/script3.js`（2533 B） | 逐字节复制 | 提供 `changeFrame/toggleSubTree/expandAllSubtrees/collapseAllSubtrees` |
| `images/home.svg` | `icons/ct_home.svg`（6322 B） | 逐字节复制，**仅目录模式** | 单文件模式不复制（§3.2） |

- 合法来源：三个文件随上游 GPL-3.0 源码仓分发；B 以**编译期内嵌**方式落地到 `crates/ct-export/assets/`（`include_str!`/`include_bytes!`），导出时按上表字节写出。运行时不读 `out/`、不读上游安装目录、不读 `/home` 外部路径。
- 资产字节必须与上游基线逐字节一致（`sha256` 入报告；§5.3 矩阵第 0 行静态资源校验）。
- 不复制字体、图标集或其他 data 文件；CSS/JS 中相对引用以外的资源缺失不补造。

## 3. 单文件模式（`single_file=true`）

### 3.1 布局

实测 `test_документ.ctb`（6 个文件）：

```
<basename>_HTML/
├── index.html                # 全部节点内联（§3.2）
├── images/5-1.png
├── images/5-2.png
├── EmbeddedFiles/5-йцукенгшщз.txt
└── res/{styles4.css, script3.js}
```

- 落盘目录名、覆盖/后缀规则、资源命名与 §2.2–2.4 相同。
- **资源不内联**：图片与内嵌文件仍以同级目录写出，HTML 内 `src`/`href` 用相对路径（与目录模式一致）；上游不做 base64 data URI（实测 `out-single/`）。
- `images/home.svg` **不复制**；`res/script3.js` 仍落盘（HTML 不引用，上游行为保留）。

### 3.2 `index.html` 内容

- `<head>` 同 §2.5，但**无**双栏、无 iframe、无 `script3.js` 引用。
- 每个节点一段 `<div class='page'>`：首锚点 `<a name="<html 文件名>"></a>`，标题 `<h1 class='title level-<深度>'>`（深度从 1 起；目录模式标题为 `<h1 class='title'>`，不带 `level-`）。
- 节点顺序 = preorder；空节点也输出页面骨架（标题 + 空 `<br/>`/`<p></p>`）。
- 链接重写：节点链接无锚点 → `#<html 文件名>`；节点链接带锚点 → `#<anchor>`（**不带** html 文件名前缀，`ct_export2html.cc:987–997`）；Web/File/Fold 链接同 §4.6。
- 目录模式的每节点独立 HTML 在单文件模式不产出；`HtmlExportReport.node_pages` 仍按节点 id 列出对应锚点名（= html 文件名），便于链接校验。

### 3.3 与目录模式的差异对照表

| 项 | 目录模式 | 单文件模式 |
| --- | --- | --- |
| 节点页文件 | 每节点一个 `.html` | 仅 `index.html`，节点内联 |
| 标题 class | `title` | `title level-<depth>` |
| 节点锚点 | 文件名即锚点（页内 `#anchor`） | `<a name="<html 文件名>">` |
| 节点+锚点链接 | `<html>#<anchor>` | `#<anchor>` |
| 节点链接（无锚点） | `<html>` | `#<html 文件名>` |
| `home.svg` | 复制 | 不复制 |
| 树导航/iframe/`script3.js` 引用 | 有 | 无 |
| 图片/内嵌文件 | 同级目录 | 同级目录（不内联） |
| `res/` 静态资源 | 都写出 | 都写出（JS 不被引用） |

## 4. HTML 渲染语义

### 4.1 文档/页面头

- 页面 `<title>`：目录模式 index 页 = 文档 basename；节点页 = 节点名（`NodeData.name`）；单文件 index 页 = 文档 basename。
- 每个节点页 body 起手 `<div class='page'>`，标题后 `<br/>`；正文块逐段渲染（§4.3）。
- 空内容节点：标题 + 空段落（实测 `<p></p>` 保留上游空行）；不省略页面。

### 4.2 富文本 span 映射（`_html_text_serialize`，`ct_export2html.cc:828–962`）

| `SpanStyle` 字段 | HTML 输出 |
| --- | --- |
| `weight`（heavy） | `<strong>…</strong>`（不输出 `font-weight` 属性） |
| 斜体 | `<em>…</em>` |
| 下划线 | `<span style="text-decoration:underline;">…</span>` |
| 删除线 | `<span style="text-decoration:line-through;">…</span>` |
| 等宽 `family=monospace` | `<code>…</code>` |
| `scale=sup` | `<sup>…</sup>` |
| `scale=sub` | `<sub>…</sub>` |
| `scale=small` | `<small>…</small>` |
| `scale=h1..h6` | `<h1>…</h1>` … `<h6>…</h6>` |
| 其他 `scale` 值 | `<span style="font-size:<prop>;">…</span>` |
| `foreground` | `color:#rrggbb`；近白前景按上游 `rgb_to_no_white` 反转为深色（阈值 2.2×max，`ct_misc_utils.cc:1606`）；输出 `#rrggbb` 小写 hex |
| `background` | `background-color:#rrggbb;` |
| `indent` | 原样 `indent:<n>;` 留在 `style`（实测 `indent:1;`） |
| `link` | 见 §4.6；`href` 为空时不包 `<a>`，仅输出转义文本 |
| `invisible` | **[B 回填]** 上游 `_html_text_serialize` 全文无 `invisible` 分支（`ct_export2html.cc` grep 0 命中）；Rust 侧不消费该属性，不写入 `style`（KD-05：core v1.0 不可表达的折叠层级不补造） |
| 其他未消费属性 | 不输出 |

- 包裹优先级（单槽内）：先 `hN` → 再 `<a>` → 再 `<small>`/`<span>` → 再 `sup`/`sub`/`code`/`strong`/`em`；与上游 `ct_export2html.cc:935–953` 同序。
- 样式属性串拼接：`<tag>:<value>;`，未知属性不追加；同一 span 多属性按 `TAG_PROPERTIES` 固定顺序输出。
- 实体转义（`str::xml_escape`）：`&`→`&amp;`、`"`→`&quot;`、`'`→`&#39;`、`<`→`&lt;`、`>`→`&gt;`；其余字符（含非 ASCII）原样 UTF-8 输出。链接文本与文本节点都转义；`href` 按 §4.6 规则不做实体转义之外的处理。

### 4.3 块与段落

- 每个文本行一个 `<p>…</p>`；块内换行拆为多个 `<p>`；中间空行产出 `<p></p>`，**末尾空行不输出**（上游 `i < lastIdx or not empty` 判断，`ct_export2html.cc:141/296/420`）。
- 列表：`<ul>/<ol>` + `<li>`，嵌套按层级增减；列表类型/序号由 `Block` 与 span 序列还原（[O] 嵌套列表边界：上游 `_html_process_list_info_change`；本轮 fixtures 未触发，Rust 当前把列表行作为普通文本行输出，未还原 `ul/ol/li` 层级，留后续列表 fixture 到位后补测）。
- RTL 段落：`<p dir="rtl">`（**[B 回填]** 上游 `rtl_for_lines` 由 `CtStrUtil::get_rtl_for_lines` 按行内文本字符派生，非段落方向属性；core v1.0 无该派生工具，M3 无 fixtures 触发 → 保持 [O]，本轮不输出 `dir="rtl"`）。
- 标题 span（h1–h6）在段落内成对闭合；相邻标题标签合并移除（`html_process_slot` 收尾替换 `</hN><hN >`）。

### 4.4 锚定对象

| 锚点类型 | HTML 输出 |
| --- | --- |
| 代码框 `CodeBox` | `<div class="codebox"><pre>…</pre></div>`，包在一个 `<p>` 内；高亮 token 为 `<span style="color:#rrggbb;font-weight:400|700">`（颜色经 `rgb_to_no_white` 反转；weight 400/700），换行 `<br />`；token 颜色来源见 §6.4 |
| 表格 `Table` | `<table class="table">`；首行 `<th>`，其余 `<td>`；空单元格输出空格；对齐：`center` → `margin-left:auto;margin-right:auto`，`right` → `margin-left:auto`，默认 `display:inline-table`；包裹 `<p>` |
| `ImagePng` | `<img src="images/<id>-<n>.png" alt="images/<id>-<n>.png" />`；带链接时外包 `<a href="…">`；对齐样式同表格 |
| `ImageAnchor` | `<a name="<anchor_name>"></a>`；不输出图片 |
| `ImageLatex` | `<img src="images/<id>-<n>.png" alt="images/<id>-<n>.png" />`（**[B 回填]** 上游 `ct_export2html.cc:489` 图片公共路径 `alt = image_rel_path`，Png/Latex 同路径；真值 `test.export.html` 实测 alt 为相对路径而非 LaTeX 源码，实现跟随真值）；占位 PNG 见 §6.3 |
| `ImageEmbFile` | `<table style="<align>"><tr><td><a href="EmbeddedFiles/<id>-<sanitized filename>">Linked file: <filename> </a></td></tr></table>`；对齐样式同表格；blob 原样落盘（§2.4/§6.2） |
| 代码型节点（`syntax != plain-text/custom-colors`） | 节点正文直接 `<pre>…</pre>`（无 `codebox` 外层），语法高亮 span 同 §4.2 |

- 锚点相对顺序 = `NodeContent.anchors` 顺序；占位 offset 不进入 HTML 文本。

### 4.5 共享节点与资源回指

- 共享节点（clone）页面渲染主节点的内容；其图片/内嵌文件 `<img>`/`<a>` href 指向主节点前缀文件名（实测 `e_10.html` → `5-1.png`、`5-йцукенгшщз.txt`）。
- 报告 `images`/`embedded_files` 以主节点 id 归属；共享节点不重复登记资源。

### 4.6 链接重写（`LinkTarget` → `href`，`ct_export2html.cc:964–1019`）

| `LinkTarget` | 目录模式 `href` | 单文件模式 `href` |
| --- | --- | --- |
| `Webs { url }` | `url` 原样（含 `http://` 前缀；不补全 scheme） | 同左 |
| `File { path }` | `file://` + `link_process_filepath(path, 文档父目录, forHtml)`；相对路径先按文档父目录 canonical，不存在则用原路径；路径分隔符转 Unix `/` | 同左 |
| `Fold { path }` | `file://` + `link_process_folderpath(...)` | 同左 |
| `Node { node_id, anchor }` | 目标存在：`<html 文件名>`；带锚点追加 `#<anchor>`；目标不存在：`href` 留空 | 目标存在：无锚点 `#<html 文件名>`；带锚点 `#<anchor>`；目标不存在：留空 |
| `Unknown(raw)` | 不包 `<a>`（上游 `None` 类型 → 空 href） | 同左 |

- `file://` 链接不做 percent-encoding；路径中的 `#`、`&`、`'`、`%` 原样保留（实测 `test_pdf_unicode_link.ctd`）；链接文本按 §4.2 转义。
- 节点链接目标在 `Document.tree` 查不到 → 不生成可点链接，文本照常转义输出。

### 4.7 不生成非法 HTML

- 所有属性值用双引号；`<img>` 自闭合；不输出未转义的裸 `<>&`；不依赖浏览器容错补全标签。
- 节点名/文件名作为锚点名时保持 UTF-8 原样（实测 `йцукенгшщз`）。

## 5. 规范化比对口径与 oracle 矩阵

### 5.1 比对分层

1. **清单层**：rel_path 集合、文件数、资源清单（images / EmbeddedFiles / res / home.svg）与报告一致。
2. **字节层**：静态资源（`res/styles4.css`、`res/script3.js`、`images/home.svg`）逐字节 SHA-256 一致；内嵌 PNG / 内嵌文件 blob 逐字节一致。
3. **HTML 文本层**：按下述归一化后逐字节/逐行 diff；目录模式逐节点页比对，单文件模式整页比对。

### 5.2 HTML 归一化（两侧同口径）

- 替换 `<title>` 内容：index 页/单文件页用文档 basename 占位（上游测试 `tests_exports.cpp` 用 `_REPLACE_TITLE_` 占位后 `ASSERT_STREQ`）；节点页标题 = 节点名，不替换。
- 不规范化：空白、换行、缩进、属性顺序（上游输出本身确定，不做空白折叠）。
- 不进入比对：上游日志中的临时路径、时间戳、`pid`；Rust 产物与 oracle 产物都不含这些字段（§5.4 可复现性）。
- 已知允许差异（§6）单独列清单，不在 diff 中静默忽略。

### 5.3 oracle 矩阵（实测基线，2026-12-27，`/tmp/ct-t33-oracle/`）

> 退出码：全部可加载 fixtures 成功导出 exit 0；`.ctx/.ctz` 口令 `7zr`（`crypt-container.md` 测试常量）。文件数 = 目录内全部文件。

| Fixture | 模式 | 文件数 | 节点 HTML | 图片 | 内嵌文件 | 备注 |
| --- | --- | --- | --- | --- | --- | --- |
| `test_документ.ctb` | 目录 | 17 | 11（index + 10 节点） | `images/5-1.png`、`5-2.png`、`home.svg` | `EmbeddedFiles/5-йцукенгшщз.txt` | 与 `.ctd/.ctx/.ctz/目录` 产物除 `<title>` 外逐字节一致 |
| `test_документ.ctb` | 单文件 | 6 | 1（index 内联 10 节点） | 同上（无 `home.svg`） | 同上 | 对 fixtures `test.export.html` 标题替换后 exact match |
| `test_документ.ctd` | 目录 | 17 | 11（index + 10 节点） | 同上 | 同上 | 与 ctb 仅 index `<title>` 不同 |
| `test_документ.ctd` | 单文件 | 6 | 1 | 同上 | 同上 | — |
| `test_документ.ctx` | 目录 | 17 | 11（index + 10 节点） | 同上 | 同上 | 口令 `7zr` |
| `test_документ.ctz` | 目录 | 17 | 11（index + 10 节点） | 同上 | 同上 | 口令 `7zr` |
| `test_папка`（多文件目录） | 目录 | 17 | 11（index + 10 节点） | 同上 | 同上 | 与 ctb 产物一致 |
| `test_папка` | 单文件 | 6 | 1 | 同上 | 同上 | — |
| `mimetype_ctb.ctb` | 目录 | 11 | 6（index + 5 节点） | `images/5-1.png`、`home.svg` | `EmbeddedFiles/5-йцукенгшщз.txt` | 无 LaTeX 图 |
| `MULTI_NODE_TEST_FIXTURE.ctd` | 目录 | 51 | 47（index + 46 节点） | `images/2-1.png`、`home.svg` | 无 | 30 分页节点 + 两组父节点 + Unicode 文件名 |
| `MULTI_NODE_TEST_FIXTURE.ctd` | 单文件 | 4 | 1 | `images/2-1.png` | 无 | 无 `home.svg` |
| `7zr.ctz` | 目录 | 5 | 2（index + 1 节点） | `images/home.svg` | 无 | 口令 `7zr`；纯文本节点 |
| `test_pdf_unicode_link.ctd` | 目录 | 5 | 2（index + 1 节点） | `images/home.svg` | 无 | `file://` 链接 Unicode/空格/特殊字符 |
| `test_pdf_unicode_link.ctd` | 单文件 | 3 | 1 | 无图片 | 无 | 无 `home.svg` |

- 静态资源基线 SHA-256（B 单测必须断言）：
  - `res/styles4.css`：`c51b7d57261816132e6007a98050a60c6cb60cdc6ffb59f426a90d13e2720fb4`
  - `res/script3.js`：`b4e14caaff39b79f28aa67758fbfe9777d6ce07a9b19ad0f59cd8366f2086ad3`
  - `images/home.svg`：`ceb9b82d09a042780f3ae9423b80c470b57773eb545c8efc50f8a38df4b7a905`
- 上游单文件回归真值：`crates/ct-testkit/fixtures/test.export.html`（`test_документ.ctb` 单文件产物；`<title>` 替换为 basename 后 exact match）。

### 5.4 可复现性

- 同一份 `Document` + 同选项 → 目录结构、文件内容、报告 SHA-256 完全一致；不依赖墙钟时间、随机数、目录 inode、绝对路径。
- HTML 内不出现源文档绝对路径；`file://` 外链按 §4.6 规则由输入路径派生，不写入导出目录的绝对前缀。
- 资源写出顺序不影响产物字节（文件内容与命名固定）。

### 5.5 验收对照命令（B 实现后）

```bash
# 目录模式：逐 fixture 跑 oracle 产物 → 清单/字节/HTML 三层 diff
cargo test -p ct-export --offline --locked
# 工作区全量门禁
cargo test --workspace --offline --locked
bash scripts/check.sh
```

## 6. 已知差异、未实现与安全边界

### 6.1 已登记上游行为（接受，不放宽模型）

- KD-04：读取期 `ImageEmbFile.file_name` 不消毒；**导出落盘层必须**按 §2.4 basename 消毒，拒绝 `../`、绝对路径、`..` 段与 symlink 逃逸；消毒后文件名冲突追加序号（[R]，上游由 `clean_from_chars_not_for_filename` 承担）。
- KD-05/KD-06：double underline、invisible 折叠层级在 core v1.0 不可表达；导出按既有 bool 语义输出，不补造层级。
- 上游对“目标父级是普通文件”静默无产出；Rust 侧收紧为 `InvalidOutputPath`（登记 KD-20）。

### 6.2 路径穿越与文件名安全

- 所有落盘路径由导出器基于 §2.2/§2.4 规则生成；不直接拼接节点名/内嵌文件名到磁盘路径。
- 内嵌文件 blob 写出前校验解析后的目标路径仍位于 `EmbeddedFiles/` 内；越界 → `InvalidOutputPath`，不删除既有目录外文件。
- 目录清理（`overwrite=true`）仅作用于解析后的落盘根本身；`_HTML002` 等后缀目录不递归清理。

### 6.3 LaTeX 图片（M3 未实现完整栅格化）

- 上游 `CtImageLatex` 调 `latex`/`dvipng` 栅格化；二进制缺失或文本不安全时回退 `ct_warning` 48×48 占位位图。M3 Rust 侧**不调外部子进程**：
  - 导出器对 `ImageLatex` 输出 `<img src="images/<id>-<n>.png" alt="…">`，占位 PNG 由 `crates/ct-export/assets/tex_placeholder.png` 内嵌静态占位图提供（**[B 回填]** 上游 `ct_warning` 48×48 回退位图无法从源码仓逐字节复现；本轮使用自生成 1×1 透明 PNG（68 B，SHA-256 `43739c566e26fd7cb88f69d3864ea34740372f5ee99acac169e090beffbce5c6`），登记为已知位图差异，HTML 结构/清单已对齐）。
  - LaTeX 源码文本进入 `alt`；不执行、不写临时 `.tex/.dvi`。
  - 完整 LaTeX 栅格化随 T3.4/PDF 排版 spike 另立任务；本任务不引入 `latex`/`dvipng` 依赖。

### 6.4 未实现 / [O] 待复核项

- 嵌套列表、RTL 段落、`invisible` 属性输出：源码行为已引，缺 fixtures 触发；本轮结论见 §4.2/§4.3 回填。`index_in_page=false` 分支：**[B 回填]** 已按源码 `ct_export2html.cc:151–153` 实现（节点页顶部 home.svg + Index 回链），合成 doc 单测覆盖；无真实 fixture 触发。
- 代码型节点语法高亮：token 颜色依赖 markup 既有 span；若 plain 代码节点在 core 中无颜色 span，M3 输出无色 `<pre>`，与上游高亮位图差异登记为已知项，不阻止 L2 清单/结构对齐。**[B 回填]** 实测 `test_документ.ctb` 的 5 个代码型节点（3/6/8/9/7）与 codebox（节点 10）在 core 模型中无高亮 span，Rust 产物为无色 `<pre>`/`<div class="codebox"><pre>`；与真值的唯一 HTML 差异即上游高亮 `<span style="color:#…;font-weight:…">` 包裹（见 verify-T3.3 §4）。
- 书签（`Document.bookmarks`）：**[B 回填]** `ct_export2html.cc` 全文无书签渲染（grep 0 命中），上游 HTML 导出不在树之外额外渲染书签面板；M3 不输出书签专节。

### 6.5 错误与边界

- 输出目录不可写、磁盘满、部分文件写出失败：`Io` 错误上抛；已写出的半成品目录不自动回滚清理（与上游事务口径对齐 [R]）；`overwrite` 清理失败保留原目录并上抛。
- 超大文档：流式逐节点渲染/写盘，不把整份 HTML 聚合成单个 `String` 后再落盘（[R] 内存上限；B 实现时按节点流式写 `index.html`/节点页）。
- 不处理 UNC/Windows 路径之外的路径怪例；`file://` 外链只做字符串与 canonical 派生。

### 6.6 依赖与写域边界

- 本任务不新增 Cargo 依赖；`ct-storage` 仅用于类型/未来加载组装，HTML 渲染纯函数不调存储读取。
- 写域：`crates/ct-export/src/html*.rs`、`crates/ct-export/assets/**`、`crates/ct-export/src/lib.rs`（仅 `pub mod html;`）、本规格、任务卡、handoff/报告。
- 禁止：改 `ct-core/**`、`ct-format/**`、`ct-storage/**`、fixtures、`scripts/**`、`status.json`、`known-diffs.md`、其他任务写域；不引入 `unsafe`。

## 7. 下游复用约束

- T3.4（PDF）：复用 `render_node_page` 的纯片段渲染与 §4.2 span 映射；页面骨架/分页由 PDF 任务自己实现。
- T3.6（CLI）：复用 `export_html_dir` + `HtmlExportOptions`；`--node`/`--node-id` → `roots`；退出码与选项矩阵由 T3.6 对齐 `ct_app.cc`。
- 测试/比对 harness（ct-testkit）：消费 `HtmlExportReport.files/images/embedded_files` 做清单与 SHA-256 校验；不得依赖 `html.rs` 内部私有函数。

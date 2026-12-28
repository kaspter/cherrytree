# T6.2 导入导出对话框接入规格（v1.0，A 阶段冻结）

> 状态：**spec v1.0（A 阶段定稿，供 B 实现 / C 独立审查）**。写域：本文件；B 阶段代码写域见任务卡 `docs/rust/plan/tasks/T6.2.md`。
> 上游基线：`out/oracle-src`（master 1.7.4 时代源码，证据 `[S]`）。下层契约：导入器见 `importers.md` v1.0；txt/html/pdf 导出契约见 `txt-export.md` / `html-export.md` / `pdf-export.md` v1.0；文档模型见 `core-model.md` v1.0；UI 外壳见 `ui-shell.md`。
> 本规格只冻结 **ct-ui 侧导入/导出控制器的纯逻辑契约**（命令映射、请求/响应类型、选项矩阵、错误映射、冒烟测试定义、写域与禁止项）；不实现文件选择对话框、不接 GPUI 视图、不改下层 crate 与 Cargo。

## 0. 范围、证据等级与复现命令

### 0.1 范围

- 输入：菜单命令 id（`commands.rs` 注册表既有条目）、显式给出的源/目标路径（手输或配置 `pick_dir_import`/`pick_dir_export` 默认值）、导出作用域与选项。
- 输出：控制器把请求分发给 `ct-import` / `ct-export` 既有入口，返回组装结果或统一错误；控制器本身不弹对话框、不发起进程、不持有 GPUI 类型。
- 覆盖：
  - 导入：12 个外部格式 + CherryTree 自身文件/目录挂载的命令分发与路径/选项编排；
  - 导出：txt / html / pdf 三种格式的整树、当前节点、当前节点及子树作用域编排，选项透传到下层导出器；
  - 头部路径默认值读写：`pick_dir_import` / `pick_dir_export`（`config-keys.md` §3 已登记）。
- 不做：rfd/GTK 文件选择器、父节点选择模态、文本编码选择对话框、选中文本作用域（`SELECTED_TEXT`）、CherryTree 另存为（`export_to_ct` 存储类型选择）、异步进度条、覆盖确认弹窗、导入节点挂载进当前树的 store 集成（归 T6.2 接线期之后的树/存储层任务，见 §10 OBS）。

### 0.2 证据等级

| 标记 | 含义 |
| --- | --- |
| [H] | 计划/规格证据：`REIMPLEMENTATION_PLAN.md` §10.7 T6.2（AU 2，`crates/ct-ui/**`，冒烟通过）、§11 验收基线。 |
| [S] | 上游源码证据：`out/oracle-src/src/ct/ct_actions_import.cc`、`ct_actions_export.cc`、`ct_imports.h`、`ct_types.h:63,332-338`。 |
| [L] | 本地 Rust 现状证据：`crates/ct-import/src/lib.rs`、`crates/ct-export/src/{lib,txt,html,pdf}.rs`、`crates/ct-ui/src/commands.rs`、`config.rs`、`error.rs`、`shell_state.rs`。 |
| [R] | 规格/任务推理，尚未有独立运行期证据。 |

上游证据定位（仓库根 `out/oracle-src/`）：

```bash
# 导入：importer 构造、单文件/目录编排、父节点选择、编码提示、节点落库
sed -n '42,155p'  src/ct/ct_actions_import.cc   # select_parent_dialog
sed -n '157,178p' src/ct/ct_actions_import.cc   # plaintext encoding prompt
sed -n '181,347p' src/ct/ct_actions_import.cc   # 12 importer + ct file/folder 入口
sed -n '349,395p' src/ct/ct_actions_import.cc   # _import_from_file / _import_from_dir
sed -n '397,494p' src/ct/ct_actions_import.cc   # _create_imported_nodes / parent attach
sed -n '68,279p'  src/ct/ct_imports.h           # importer interface + 12 实现类
# 导出：ct 另存、PDF/打印、HTML、TXT、文件名派生
sed -n '58,170p'  src/ct/ct_actions_export.cc   # export_to_ct
sed -n '195,275p' src/ct/ct_actions_export.cc   # _export_print（PDF/打印）
sed -n '278,361p' src/ct/ct_actions_export.cc   # _export_to_html
sed -n '364,450p' src/ct/ct_actions_export.cc  # _export_to_txt
sed -n '452,512p' src/ct/ct_actions_export.cc   # pdf/txt 文件名与目录派生
grep -n "enum class CtExporting\|include_node_name\|single_file" src/ct/ct_types.h
```

本地现状定位（worktree 根）：

```bash
grep -n "pub fn import_path\|pub enum ImportFormat\|pub struct ImportResult\|pub enum ImportError" crates/ct-import/src/lib.rs crates/ct-import/src/error.rs
grep -n "pub fn export_txt_document\|pub fn export_txt_dir\|pub fn export_html_dir\|pub fn export_pdf" crates/ct-export/src/*.rs
grep -n '"import_\|"export_' crates/ct-ui/src/commands.rs
```

## 1. 上游行为冻结（Rust 映射依据）

### 1.1 导入编排 [S]

1. 菜单按 importer 固定构造对应类（`ct_actions_import.cc:181-347`）；上游不做内容嗅探，格式由菜单项固定，仅 `Auto` 路径在 Rust 侧按扩展名探测（见 `importers.md` §2.2）。
2. 单文件：文件选择 → 记录 `pickDirImport = dirname(filepath)`（`:199,227,359`）；纯文本 importer 弹编码选择（`:157-178`，v1 不实现，UTF-8 only）；`import_file(path)` 返回节点树。
3. 目录：目录选择 → 记录 `pickDirImport`（`:382`）；`CtImports::traverse_dir` 递归遍历合并同名节点。
4. 落库前弹父节点选择（`select_parent_dialog`，`:42-155`）：`The Tree Root`（空迭代器）或 `The Selected Node`；取消则整组导入中止。
5. 节点挂载：`dummy_root` 为真时跳过顶层包装根；否则整棵树挂到父节点下（`:483-490`）；内部断链按节点名回填（`:422-427`）；落库后 `nodes_sequences_fix` 并标记文档 dirty（`:492-493`）。

### 1.2 导出编排 [S]

- 作用域枚举 `CtExporting`（`ct_types.h:63`）：`NONESAVE`、`NONESAVEAS`、`SELECTED_TEXT`、`CURRENT_NODE`、`CURRENT_NODE_AND_SUBNODES`、`ALL_TREE`。v1 控制器支持 `CURRENT_NODE`、`CURRENT_NODE_AND_SUBNODES`、`ALL_TREE`；`SELECTED_TEXT` 与 `NONESAVEAS` 推迟（§10）。
- 导出选项 `CtExportOptions`（`ct_types.h:332-338`）：`include_node_name=true`、`new_node_page=false`、`index_in_page=true`、`single_file=false`、`subfolders=false`、`exclude_node_id=false`、`include_empty_parents=false`；各格式在 Rust 侧对应 `TxtExportOptions` / `HtmlExportOptions` / `PdfExportOptions`，默认值以下层规格为准。
- PDF/打印：当前节点 / 节点及子树 / 整树 / 选段四路径（`ct_actions_export.cc:212-269`）；HTML 四路径 + 单文件/目录模式（`:298-352`）；TXT 四路径 + 单文件/目录 + 子目录镜像（`:383-444`）。
- 文件名派生：节点层级名净化为文件名；TXT 目录名后缀 `_TXT`；扩展名缺失补 `.txt`/`.pdf`；目标已存在时由选项 `overwrite` 决定覆盖或递增后缀（目录冲突细节归下层导出器规格）。
- 另存为 CherryTree（`export_to_ct`，`:58-170`）：存储类型/口令选择、覆盖确认、当前文件不可覆盖警告；v1 不接入（§10）。

### 1.3 本地 Rust 契约现状 [L]

- `ct-import`：`import_path(path: &Path, format: Option<ImportFormat>) -> Result<ImportResult, ImportError>`；`ImportResult { document, format, source, node_count, warnings }`；`ImportError` 变体 `Io/UnsupportedFormat/InvalidData/Decode`。
- `ct-export`：
  - TXT：`export_txt_document(&Document, out_dir, &TxtExportOptions) -> Result<TxtExportReport, TxtExportError>`；`export_txt_dir(source, out_dir, options, password)`。
  - HTML：`export_html_dir(&Document, out_dir, &HtmlExportOptions) -> Result<HtmlExportReport, HtmlExportError>`。
  - PDF：`export_pdf(&Document, out_dir, &PdfExportOptions) -> Result<PdfExportReport, PdfExportError>`。
- `ct-ui`：`commands.rs` 注册表已含全部导入/导出命令 id 与标签（见 §3 表）；`UiConfig` 尚未读取 `pick_dir_import/pick_dir_export`（§6.2）；`UiError` 现有 Config/Theme/Commands/Shortcut/UnknownTheme 变体，需追加导入/导出错误变体。

## 2. 冻结的控制器契约

### 2.1 模块固定路径

- 唯一控制器模块：`crates/ct-ui/src/import_export.rs`（**不**使用 `dialogs/import_export.rs` 子路径；规格在此冻结唯一路径）。
- `lib.rs` 导出 `pub mod import_export;` 与需要的类型 re-export；除 `lib.rs` 模块声明外，控制器代码全部落在该文件。
- 控制器为纯逻辑：函数签名只出现 `std::path::Path`、`ct_core::Document`、`ct-import`/`ct-export` 的公开类型与本规格定义的请求/响应/错误类型；**不出现** `gpui_kit`/`gpui`/视图实体/事件/上下文类型。

### 2.2 导入请求与响应

```rust
/// 导入父节点目标（上游 select_parent_dialog 的两个分支；模态选择推迟）。
pub enum ImportParent {
    /// 挂到文档树根。
    Root,
    /// 挂到当前选中节点下（由接线层解析 `ct_core::NodeId`）。
    SelectedNode(ct_core::NodeId),
}

/// 导入请求：命令 id 解析后的格式 + 源路径 + 挂载目标。
pub struct ImportRequest {
    pub format: ct_import::ImportFormat,
    pub source: PathBuf,
    pub parent: ImportParent,
}

/// 导入成功结果：组装好的游离文档 + 下层 warnings 透传。
pub struct ImportOutcome {
    pub document: ct_core::Document,
    pub format: ct_import::ImportFormat,
    pub node_count: usize,
    pub warnings: Vec<ct_import::ImportWarning>,
}
```

控制器入口（签名冻结）：

```rust
pub fn run_import(request: &ImportRequest) -> Result<ImportOutcome, ImportControllerError>;
```

- 内部调用 `ct_import::import_path(&request.source, Some(request.format))`；`Auto` 由命令映射表决定，控制器不做扩展名嗅探以外的推断。
- `parent` 仅作为结果元数据透传；把 `document` 挂载进当前树的 store 集成不在本任务（§10 OBS-02）。
- 路径校验：源路径不存在 / 不是目录或不是文件导致的下层错误原样映射，控制器不自行 `fs::metadata` 重复判定。

### 2.3 导出请求与响应

```rust
/// 导出格式（v1 三种；CherryTree 另存为不在内）。
pub enum ExportFormat { Txt, Html, Pdf }

/// 导出作用域（对齐上游 CtExporting 的 v1 子集）。
pub enum ExportScope {
    /// 当前选中节点本身。
    CurrentNode,
    /// 当前选中节点及其全部后代。
    NodeAndSubnodes,
    /// 整棵树。
    AllTree,
}

/// 导出请求：文档 + 格式 + 作用域 + 目标目录 + 选项透传。
pub struct ExportRequest<'a> {
    pub format: ExportFormat,
    pub scope: ExportScope,
    pub document: &'a ct_core::Document,
    /// 文档源文件 basename（含扩展名），透传给 html/pdf 选项；纯目录派生用。
    pub document_basename: String,
    /// 目标目录（文件导出时为文件所在目录）。
    pub target_dir: PathBuf,
    /// TXT 选项；Html/Pdf 控制器按格式取用对应字段。
    pub txt_options: ct_export::TxtExportOptions,
    pub html_options: ct_export::HtmlExportOptions,
    pub pdf_options: ct_export::PdfExportOptions,
}

/// 统一导出结果（按格式携带下层报告；类型路径见 ct-export 各模块）。
pub enum ExportOutcome {
    Txt(ct_export::txt::TxtExportReport),
    Html(ct_export::html::HtmlExportReport),
    Pdf(ct_export::pdf::PdfExportReport),
}
```

控制器入口（签名冻结）：

```rust
pub fn run_export(request: &ExportRequest<'_>) -> Result<ExportOutcome, ExportControllerError>;
```

- `scope` 到下层 `roots`/`include_subnodes` 的映射：
  - `AllTree` → `roots=None, include_subnodes=true`；
  - `CurrentNode` → `roots=Some(当前选中节点 id)`，`include_subnodes=false`；
  - `NodeAndSubnodes` → `roots=Some(当前选中节点 id)`，`include_subnodes=true`。
  - 接线层负责提供选中节点 id；控制器在 `roots` 所需 id 缺失时返回 `ExportControllerError::MissingSelection`。
- 下层选项结构按格式选用：TXT → `txt_options`；HTML → `html_options`（`document_basename` 回填）；PDF → `pdf_options`（`document_basename` 回填）。
- 控制器不补扩展名、不净化文件名、不创建目录以外的父目录（下层导出器负责）。

### 2.4 错误矩阵

控制器错误经 `thiserror` 实现 `Clone + Send + Sync + 'static`，生产路径无 `panic!`/`unwrap`/`expect`/`unreachable!`；错误消息面向诊断，不包含系统路径以外的敏感信息。

| 变体 | 触发条件 | 来源映射 |
| --- | --- | --- |
| `ImportControllerError::Import { source: PathBuf, message: String }` | `ct_import::import_path` 返回 `ImportError`（Io/UnsupportedFormat/InvalidData/Decode） | 下层错误 Display 拼接 |
| `ExportControllerError::Export { source: PathBuf, message: String }` | `ct-export` 三个入口返回各自 `*ExportError` | 下层错误 Display 拼接 |
| `ExportControllerError::MissingSelection` | 作用域需要选中节点但当前无选中项 | 控制器本地判定，对齐上游 `_is_there_selected_node_or_error` 前置（`ct_actions_export.cc:60,203,286,373`） |
| `ExportControllerError::InvalidRequest(String)` | 请求内部不一致（如 basename 为空、target_dir 为空） | 控制器本地判定 |

`UiError`（`crates/ct-ui/src/error.rs`）追加 `Import(#[from] ImportControllerError)`、`Export(#[from] ExportControllerError)` 两个变体；下层 crate 错误类型不直接出现在 `UiError` 边界。

## 3. 命令 id ↔ 格式映射表

`commands.rs` 既有 id（`[L]`，`crates/ct-ui/src/commands.rs:1506-1695`）到控制器请求的冻结映射：

| 命令 id | 上游 importer / 动作 | `ImportFormat` | 路径类型 |
| --- | --- | --- | --- |
| `import_html_file` | CtHtmlImport | `Html` | 文件 |
| `import_txt_file` | CtPlainTextImport | `PlainText` | 文件 |
| `import_md_file` | CtMDImport | `Markdown` | 文件 |
| `import_tomboy` | CtTomboyImport（Tomboy/Gnote 同 importer） | `Tomboy` | 文件 |
| `import_gnote` | CtTomboyImport | `Tomboy` | 文件 |
| `import_zim` | CtZimImport | `Zim` | 目录 |
| `import_keepnote` | CtKeepnoteImport | `KeepNote` | 目录 |
| `import_mempad` | CtMempadImporter | `Mempad` | 文件 |
| `import_indented_list` | CtIndentedListImporter | `IndentedList` | 文件 |
| `import_treepad` | CtTreepadImporter | `Treepad` | 文件 |
| `import_leo` | CtLeoImporter | `Leo` | 文件 |
| `import_rednotebook` | CtRedNotebookImporter | `RedNotebook` | 文件 |
| `import_notecase` | CtNoteCaseHTMLImporter | `NoteCase` | 文件 |
| `import_ct_file` | 挂载 CherryTree 文件 | 不在 ct-import 范围（存储挂载，§10 OBS-03） | 文件 |
| `import_ct_folder` | 挂载 CherryTree 目录 | 不在 ct-import 范围（§10 OBS-03） | 目录 |

导出命令 id：

| 命令 id | `ExportFormat` | 默认作用域（由接线层 UI 选择覆盖） |
| --- | --- | --- |
| `export_txt` | `Txt` | `AllTree`（自动路径）；交互路径由接线层选择 |
| `export_html` | `Html` | `AllTree` |
| `export_pdf` | `Pdf` | `AllTree` |
| `export_ct` | 另存为 CherryTree | 不在本任务（§10 OBS-03） |

> 命令 id 到映射的解析函数落在 `import_export.rs`，返回 `Option<ImportCommand>` / `Option<ExportCommand>`；未知 id 返回 `None`，与注册表既有行为一致。

## 4. 选项矩阵

| 选项 | TXT | HTML | PDF | 上游来源 |
| --- | --- | --- | --- | --- |
| `include_node_name` | ✓ `TxtExportOptions` | ✓ `HtmlExportOptions` | ✓ `PdfExportOptions` | `ct_types.h:332` |
| `single_file` | ✓ | ✓ | — | `ct_types.h:335` |
| `subfolders` | ✓ | — | — | `ct_types.h:336` |
| `exclude_node_id` | ✓ | — | — | `ct_types.h:337` |
| `include_empty_parents` | ✓ | — | — | `ct_types.h:338` |
| `new_node_page` | — | — | ✓ | `ct_types.h:333` |
| `index_in_page` | — | ✓ | — | `ct_types.h:334` |
| `include_subnodes` | — | ✓ | ✓ | 下层导出器 roots 语义 |
| `overwrite` | ✓ | ✓ | ✓ | 下层导出器冲突策略 |

- 控制器不新增选项字段；上游有而下层选项未覆盖的字段（如 TXT 以外的子目录镜像细节）以现有下层规格为准，不回填到控制器。
- 选项默认值由各 `*ExportOptions::default()` 提供；控制器只在请求显式给定时覆盖。

## 5. 路径与目录默认值

- 源/目标路径由调用方显式传入；控制器不弹文件选择器、不调用 `rfd`、不调用系统对话框 API。
- `pick_dir_import` / `pick_dir_export`（`config-keys.md` §3，上游 `pickDirImport/pickDirExport`）作为路径输入的默认值来源：接线层在构造请求时读取；控制器接收解析后的 `PathBuf`，不直接读配置文件。
- 导入完成后回写默认目录的行为（上游 `:199,227,359,382,464,491`）归接线层/配置层；控制器只在结果中暴露实际使用的源/目标路径。
- 相对路径以调用方给定的 base dir 解析；控制器不做 `canonicalize`（对齐 config-keys 读入口径，canonicalize 由配置层负责）。

## 6. 测试矩阵（冒烟通过定义）

“冒烟通过”= headless 临时目录内完成一次导入→导出闭环，并断言产物与错误路径全部可重跑；不依赖 GUI、不依赖网络、不依赖 oracle 二进制。

| # | 用例 | 构造 | 断言 |
| --- | --- | --- | --- |
| E-01 | 纯文本文件导入 | `tempfile` 写 `.txt`（UTF-8，多行） | `run_import` 成功；`node_count >= 1`；`warnings` 可空；document 非空 |
| E-02 | Markdown 文件导入 | `tempfile` 写 `.md`（标题 + 粗体） | 成功；`format == Markdown`；节点名来自首行 |
| E-03 | 目录导入（KeepNote 形态） | 临时目录放 `page.html` 等 fixture 形态文件 | 成功；目录被识别为目录格式；`node_count` 与 fixture 规则一致 |
| E-04 | 未知扩展名导入 | 无后缀 / 未登记扩展名文件 | 失败，映射为 `ImportControllerError::Import` |
| E-05 | 源路径不存在 | 随机不存在路径 | 失败，`ImportControllerError::Import`，消息含路径 |
| E-06 | TXT 整树导出 | E-01 导入得到的 Document → 临时目录 | `ExportOutcome::Txt`；报告 `files` 非空；每个报告文件存在于磁盘且 `bytes_written > 0` |
| E-07 | HTML 整树导出 | 同一 Document → 临时目录 | `ExportOutcome::Html`；报告 `files` 非空；`res/` 静态资源存在（对齐 html-export 规格） |
| E-08 | PDF 整树导出 | 同一 Document → 临时目录 | `ExportOutcome::Pdf`；报告 `size > 0`；`pages >= 1` |
| E-09 | 作用域缺选中节点 | `CurrentNode`/`NodeAndSubnodes` 且无选中项 | 失败，`ExportControllerError::MissingSelection` |
| E-10 | 目标目录不可写 | 指向不存在且不可创建的路径（如 `/proc/ct-nope` 下） | 失败，`ExportControllerError::Export` |
| E-11 | 命令 id 映射 | 注册表全部导入/导出 id 逐个解析 | 已知 id 命中 §3 表；未知 id 返回 `None`；`export_ct`/`import_ct_*` 不映射到 v1 控制器 |
| E-12 | 选项透传 | 构造 `single_file=true` 的 TXT/HTML 请求 | 下层报告呈现单文件产物形态（对照下层规格断言） |

测试放 `crates/ct-ui/tests/import_export.rs`；临时目录用 `tempfile`（已在 workspace 基线）；fixture 只读复用 `crates/ct-testkit/fixtures/`，不复制、不修改。

## 7. 验收命令（离线，预期 exit 0）

```bash
source /home/user/Doubao/chats/38461984709403650/cherrytree/scripts/m4-env.sh
flock /tmp/ct-cargo.lock timeout 2400s cargo test -p ct-ui --test import_export --offline --locked
flock /tmp/ct-cargo.lock timeout 2400s cargo fmt --check -p ct-ui
flock /tmp/ct-cargo.lock timeout 2400s cargo clippy -p ct-ui --all-targets --offline --locked -- -D warnings
```

- 开发期只跑 `-p ct-ui` 目标测试；不跑全量 workspace、不跑 `scripts/check.sh`（归 A0 合并前统一执行）。
- A0 需在 B 开工前把内部首方依赖加入 `crates/ct-ui/Cargo.toml`（见 §8）；B 不得改 `Cargo.toml`/`Cargo.lock`。

## 8. 前置依赖（A0 动作，B 不得自行处理）

1. **内部 path 依赖**：`crates/ct-ui/Cargo.toml` 的 `[dependencies]` 增加：
   ```toml
   ct-import = { path = "../ct-import" }
   ct-export = { path = "../ct-export" }
   ```
   属首方内部路径依赖，**不是**新三方 crate；由 A0 统一提交并刷新 `Cargo.lock`。B 阶段发现还缺哪个公开类型/函数时，写 handoff 提报 A0，不自行扩依赖。
2. `ct-ui` 对 `ct-import`/`ct-export` 的可见性仅限本规格 §2 列出的公开 API；下层类型若暴露需经 crate 公开导出，不由控制器跨模块访问私有项。

## 9. 写域与禁止项

### 9.1 B 阶段写域

- `crates/ct-ui/src/import_export.rs`（新建）；
- `crates/ct-ui/src/lib.rs`（仅模块声明与 re-export）；
- `crates/ct-ui/src/error.rs`（追加两个控制器错误变体及 `From` 转换）；
- `crates/ct-ui/tests/import_export.rs`；
- `docs/rust/plan/reports/T6.2.md`、`docs/rust/reports/verify-T6.2.md`、handoff 增量（B/C 回填）。

### 9.2 禁止

- 不改 `crates/ct-import/**`、`crates/ct-export/**`、`crates/ct-core/**`、`ct-format`、`ct-storage`、`ct-testkit` 业务代码；
- 不改 `Cargo.toml`/`Cargo.lock`；不引入任何新三方 crate（含 `rfd`、`gtk`、`glib`、`gettext` 绑定）；
- 不实现文件/目录选择对话框、父节点模态、编码选择弹窗、覆盖确认弹窗；
- 控制器函数签名与测试中不出现 GPUI 类型；不发起进程/网络/文件写入以外的副作用；
- 不改 fixtures、scripts、`status.json`、`known-diffs.md`、decisions、blockers；
- `#![forbid(unsafe_code)]` 保留；生产路径无 `panic!`/`unwrap`/`expect`/`unreachable!`（单测断言除外）。

## 10. 推迟项 / 已知边界（OBS）

- **OBS-01**：`SELECTED_TEXT` 作用域（选段偏移起止）依赖 T5.3 选区/文本缓冲接线；v1 控制器不接受选段作用域。
- **OBS-02**：导入节点挂载进当前树的 store 集成（父节点插入、序列修复、断链回填、dirty 标记）归树/存储层后续任务；v1 只返回组装文档。
- **OBS-03**：CherryTree 文件/目录挂载（`import_ct_file`/`import_ct_folder`）与另存为（`export_ct`）走 `ct-storage` 读写路径，不在 ct-import/ct-export 范围。
- **OBS-04**：纯文本编码选择（上游 `:157-178`）；v1 维持 UTF-8 only（对齐 importers 规格编码口径）。
- **OBS-05**：异步进度、导入/导出完成后自动打开目标目录（上游 `:353-355`）归接线层。
- **OBS-06**：`pick_dir_import/pick_dir_export` 的配置读写接入与持久化，归配置层任务；v1 请求直接带路径。

## 11. 假设与对齐标注

- **[T3.2-ALIGN]** TXT 产物布局、冲突策略、报告字段以 `txt-export.md` v1.0 为准。
- **[T3.3-ALIGN]** HTML 目录/单文件布局、资源清单以 `html-export.md` v1.0 为准。
- **[T3.4-ALIGN]** PDF 产物、分页与报告以 `pdf-export.md` v1.1 为准。
- **[T3.5-ALIGN]** 导入格式、节点树与错误类型以 `importers.md` v1.0 为准。
- **[T4.1-ALIGN]** 命令注册表、配置与 shell 状态现状以 `ui-shell.md` 为准；控制器接线进菜单事件归 T4.1 后续视图层任务。

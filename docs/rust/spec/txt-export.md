# TXT 导出规格（T3.2，v1.0，A 阶段冻结）

> 状态：**spec v1.0**（T3.2 A 阶段，2026-12-27）。本文件只冻结契约、布局/命名/渲染规则与比对口径，不含实现代码；B 阶段按本文件在 `crates/ct-export/src/txt*.rs` 实现。
> 上游基线：`giuspen/cherrytree` `master @ 1d4923ea`（v1.7.4 时代）；行为真值取自上游源码与本地 oracle 二进制（CherryTree 1.7.4，`scripts/oracle/cherrytree.sh`）实测。
> 共享契约：模型字段以 `core-model.md` v1.0 为准；富文本 IR/span 样式以 `richtext-markup.md` v1.0 为准；存储读入与错误类型以 `ctb-schema.md`/`ctd-schema.md`/`crypt-container.md`/`multifile-schema.md` 为准；已知差异处置见 `known-diffs.md`。本规格不修改 `ct-core`/`ct-format`/`ct-storage`/读侧契约。

## 0. 范围、证据等级与边界

### 0.1 范围

- 输入：`ct_core::Document`（节点树 + 书签 + 锚定对象 + 富文本 IR），或一个源文档路径（`.ctb`/`.ctd`/`.ctx`/`.ctz`/多文件目录）。
- 输出：UTF-8 纯文本，单文件 `.txt` 或镜像/扁平的 `.txt` 文件集合。
- 覆盖：CLI 自动导出路径（`--export_to_txt_dir`、`--export_single_file`、`--export_overwrite`、`--password`）对应的全部行为；节点标题行、正文槽拼接、代码框/表格/LaTeX 锚点渲染、文件名净化与去重、目录冲突策略、共享节点、空节点。

### 0.2 不在本任务范围（边界）

- 不实现 HTML 导出（T3.3）、PDF/打印（T3.4）、导入器（T3.5）、CLI 选项解析与退出码（T3.6）。
- 不读取/应用用户配置 `h_rule` 等首选项；水平分隔线取冻结默认值（§4.4）。
- 不实现 GUI 对话框的交互式选择（当前节点/节点及子树/选中文本）；`CtExportOptions` 中仅与文件落盘相关的选项进入本规格 API。
- 不生成书签清单、索引文件、目录导航、图片/嵌入文件资源副本（txt 导出上游本就不落盘资源，见 §4）。
- 不做编码恢复、坏文档 sanitize、Unicode 归一化比较之外的格式修复；不读取系统时钟。

### 0.3 证据等级

| 标记 | 来源 |
| --- | --- |
| [S] | 上游 `out/oracle-src/src/ct/ct_export2txt.cc/.h`、`ct_actions_export.cc`、`ct_app.cc`、`ct_types.h`（`CtExportOptions`）、`ct_misc_utils.cc/.h`（`get_node_hierarchical_name`、`get_unique_export_stem`、`clean_from_chars_not_for_filename`、`get_portable_filename`、`text_file_set_contents_add_cr_on_win`）、`ct_filesystem.cc`（`prepare_export_folder`）、`ct_table.cc`/`ct_table_light.cc`（`write_strings_matrix`）、`ct_const.h`（`HORIZONTAL_RULE_DEFAULT`、`MAX_FILE_NAME_LEN`） |
| [H] | `core-model.md` §2.2/§4/§5/§6、`richtext-markup.md` §1.4/§2.3、`canonical-dump.md` §3、`known-diffs.md` KD-04/05/06/09、`REIMPLEMENTATION_PLAN.md` §10.4 T3.2、`acceptance.md` L2 |
| [T] | fixtures：`test_документ.ctb/.ctd/.ctx/.ctz`、`test_папка`（多文件）、`MULTI_NODE_TEST_FIXTURE.ctd`、`7zr.ctz`、`mimetype_ctb.ctb`、`SourCherry`；oracle 1.7.4 实测（§6.3 矩阵） |
| [O] | 上游行为在当前 fixture/oracle 下未能直接确认，列入 §8 未决项，规格不得写成定论 |

复现取证：

```bash
git show master:src/ct/ct_export2txt.cc | sed -n '32,173p;176,233p'
git show master:src/ct/ct_actions_export.cc | sed -n '187,193p;363,450p;470,512p'
git show master:src/ct/ct_app.cc | sed -n '489,504p;574,613p;879,892p'
git show master:src/ct/ct_misc_utils.cc | sed -n '174,295p;296,359p;502,512p'
git show master:src/ct/ct_filesystem.cc | sed -n '459,477p'
```

### 0.4 与上游的实现口径差异（先声明）

- 上游把写失败收集后抛 `std::runtime_error`，由 `CtApp::on_open` 捕获记日志、CLI 仍 exit 0；Rust 侧 API 以 `Result` 返回结构化错误（§1.4），CLI 退出码映射留 T3.6。
- 上游文件名去重键用 GLib `g_utf8_normalize`（NFC）+ `g_utf8_casefold`；Rust 侧用等价的 Rust Unicode 规范化/折叠（若无现成依赖，先在 std/既有依赖内实现，需新依赖走 A0 提报，见任务卡禁止边界）。
- 上游 `hRule` 来自用户配置；本任务冻结默认常量，配置覆盖转后续版本（§4.4）。

## 1. 冻结公开 API

导出位置：`ct-export` crate（`crates/ct-export/src/`）。B 只在自己的 `txt*.rs` 与 `lib.rs` 最小导出行内改动；`lib.rs` 允许新增 `pub mod txt;`（以及必要的 re-export），不得重构共享代码（T3.3/T3.4/T3.5 后续并行使用同一 crate）。

### 1.1 选项结构（冻结）

```rust
/// Options for the plain-text exporter. Mirrors upstream `CtExportOptions`
/// (ct_types.h:330) plus the CLI-level overwrite flag.
#[derive(Debug, Clone)]
pub struct TxtExportOptions {
    /// Prefix each exported node with a `#`-marked heading line carrying its name.
    /// Upstream default: `true`.
    pub include_node_name: bool,

    /// Mirror the node tree as subfolders (one folder per non-leaf node).
    /// Default: `false` (flat directory export).
    pub subfolders: bool,

    /// Omit the node id from generated file/folder stems. Default: `false`.
    pub exclude_node_id: bool,

    /// Also write a `.txt` for a non-empty-looking parent that has children when
    /// it would otherwise be folder-only. Default: `false`.
    pub include_empty_parents: bool,

    /// Concatenate the whole tree into a single `.txt` instead of a directory.
    /// Default: `false`.
    pub single_file: bool,

    /// Replace an existing destination directory. Default: `false` (pick a
    /// suffixed sibling, see §2.2).
    pub overwrite: bool,
}

impl Default for TxtExportOptions {
    /// Mirrors upstream defaults: `include_node_name = true`, all others `false`.
    fn default() -> Self { ... }
}
```

- `single_file` 为真时，`subfolders`/`exclude_node_id`/`include_empty_parents` 不参与布局（上游 `nodes_all_export_to_txt` 单文件分支不读这三项）。
- 上游 `new_node_page`、`index_in_page` 只影响 HTML/PDF 分页，txt 导出不使用，不进入本结构。

### 1.2 文档级入口（IR → txt，不读盘）

```rust
/// Export an in-memory [`ct_core::Document`] to plain text.
///
/// Pure with respect to the model: `document` is borrowed immutably; no anchor
/// blob or source file is copied. Writes are performed under `out_dir` (or a
/// suffixed sibling when collision handling applies).
pub fn export_txt_document(
    document: &ct_core::Document,
    out_dir: &std::path::Path,
    options: &TxtExportOptions,
) -> Result<TxtExportReport, TxtExportError>;
```

- `out_dir`：目标目录（不必预先存在；单文件模式下是输出文件所在目录）。
- 不接受口令：`Document` 已在内存中。

### 1.3 路径级入口（源文档 → txt，含格式识别与加载）

```rust
/// Detect the document format from `source`, load it, then export to plain text.
///
/// `password` is used only for `.ctx` / `.ctz`; it is ignored for other
/// formats. A missing/incorrect password surfaces as `TxtExportError::Storage`.
pub fn export_txt_dir(
    source: &std::path::Path,
    out_dir: &std::path::Path,
    options: &TxtExportOptions,
    password: Option<&str>,
) -> Result<TxtExportReport, TxtExportError>;
```

格式识别规则（对齐上游 `fs::get_doc_type_from_file_ext` / 目录判定）：

| 源路径 | 加载器（`ct-storage` 既有公开 API） |
| --- | --- | 目录（非符号链接） | `ct_storage::multifile::load_multifile` |
| `.ctb`（ASCII 大小写不敏感） | `ct_storage::ctb::load_ctb` |
| `.ctd` | `ct_storage::ctd::load_ctd` |
| `.ctx` | `ct_storage::crypt::load_encrypted`（`password` 必须为 `Some`） |
| `.ctz` | `ct_storage::crypt::load_encrypted`（`password` 必须为 `Some`） |
| 其他 | `TxtExportError::UnsupportedFormat` |

- 加载得到的 `Document` 交给 `export_txt_document`；`storage_kind` 不影响文本内容。
- `.ctx`/`.ctz` 未给口令：由 crypt 加载器报错，映射为 `TxtExportError::Storage`。

### 1.4 错误类型（冻结）

```rust
#[derive(Debug, thiserror::Error)]
pub enum TxtExportError {
    /// Filesystem I/O failure while reading the source or writing an export file.
    #[error("I/O error at {path}: {source}")]
    Io {
        path: std::path::PathBuf,
        #[source]
        source: std::io::Error,
    },

    /// The source document could not be loaded (storage / decrypt / parse failure).
    #[error("cannot load document: {0}")]
    Storage(#[source] Box<dyn std::error::Error + Send + Sync + 'static>),

    /// The source path is not a supported CherryTree document.
    #[error("unsupported document format: {0}")]
    UnsupportedFormat(std::path::PathBuf),

    /// Option combination is invalid (e.g. single_file with a nonexistent tree,
    /// or a password supplied for an unencrypted document).
    #[error("invalid export option: {0}")]
    InvalidOption(String),

    /// A destination file could not be written after all write attempts.
    #[error("write failed for {path}: {message}")]
    WriteFailed {
        path: std::path::PathBuf,
        message: String,
    },
}
```

- 类型必须实现 `Display + std::error::Error + Send + Sync + 'static`；实现路径不允许 `panic!`/`unwrap`/`expect`（除单测），不依赖 `unsafe`（`#![forbid(unsafe_code)]` 由 crate 根既有）。
- 上游加载器错误（`StorageError`/`CtdError`/`CryptError`/`MultifileError`）统一打包进 `Storage(Box::new(e))`；B 不得为类型可见性反向修改 `ct-storage`。

### 1.5 导出报告（冻结）

```rust
#[derive(Debug, Clone)]
pub struct TxtExportReport {
    /// Actual destination directory (may be a suffixed sibling in non-overwrite mode).
    pub root_dir: std::path::PathBuf,
    /// Relative paths of every written `.txt` file, in preorder order.
    pub files: Vec<std::path::PathBuf>,
    /// Number of nodes traversed.
    pub node_count: usize,
    /// Total bytes written to `.txt` files.
    pub bytes_written: u64,
}
```

## 2. 导出布局与命名

### 2.1 三种落盘形态（对应上游 `nodes_all_export_to_txt`）

| 形态 | 条件 | 产物 |
| --- | --- | --- |
| 单文件 | `options.single_file == true` | 一个 `<out_dir>/<源文档名>.txt`，整树前序拼接（§3.1） |
| 扁平目录 | `subfolders == false`（默认） | 每个节点一个 `.txt`，全部位于根目录下，文件名含层级路径与节点 id |
| 子目录镜像 | `subfolders == true` | 目录镜像层级；非叶子节点同时有同名文件夹与（按 §2.4 规则）`.txt` |

### 2.2 目标根目录（上游 `_get_txt_folder` + `prepare_export_folder`）

- 目录形态根目录名：`sanitize(basename(source)) + "_TXT"`（basename 保留原始扩展名；`sanitize` 规则见 §2.5）。实测样例：`test_документ.ctb_TXT`、`test_папка_TXT`、`MULTI_NODE_TEST_FIXTURE.ctd_TXT`。
- 冲突策略：
  - `overwrite == false`：若目标根目录已存在，依次取同级兄弟 `{根名}002`、`{根名}003`……（三位十进制补零），直到不存在；报告 `root_dir` 为实际落盘目录。
  - `overwrite == true`：已存在的根目录先整体移除（`remove_all`）再创建。
- 单文件形态：输出文件为 `<out_dir>/<basename(source)>.txt`；文件已存在时直接覆盖（上游 `_get_txt_filepath` 对普通文件 `remove` 后重写，无兄弟后缀）。
- 上游目录创建权限 `0777`；Rust 侧按平台默认目录权限落盘即可，不强制 umask 语义。

### 2.3 扁平目录文件名（`subfolders == false`）

- 默认（`exclude_node_id == false`）：`<层级路径>_<node_id>.txt`，其中：
  - 层级路径：从根到叶，各级节点名经 `sanitize` 后用 `--` 连接；
  - 尾部 `_<node_id>` + `.txt`。
  - 实测样例：`b_2.txt`、`b--c_3.txt`、`b--sh--html_8.txt`、`йцукенгшщз_1.txt`、`Paging_-_30_nodes_11.txt`、`Other-parent--A_9.txt`、`PDF_link_repro_(Unicode_Windows_path)_46.txt`。
- `exclude_node_id == true`：`<层级路径>.txt`，层级名净化后去重（§2.5）。
- 所有节点（含空节点、叶子节点）在扁平形态下都落一个 `.txt`（上游 `tests_export_txt_folders.cpp:136`：无子目录模式下每个节点都导出）。

### 2.4 子目录镜像布局（`subfolders == true`）

- 节点 stem：默认 `<节点名>_<node_id>`；`exclude_node_id == true` 时为 `<节点名>`（净化后）。
- 有子节点的节点：创建 `<root>/<stem>/` 文件夹；递归子节点落该文件夹下。
- 文件落盘规则（上游 `ct_export2txt.cc:90`）：
  - 无子女节点；或 `include_empty_parents == true`；或节点本身非空（正文净化后非空白，或存在锚定对象）——满足其一才写 `<root>/<stem>.txt`；
  - 否则仅有文件夹、无 `.txt`（空父节点折叠为文件夹）。
- 空叶子节点（无子女、正文空白、无锚点）在子目录形态下仍落 `.txt`（上游 `tests_export_txt_folders.cpp:110`）。
- 重复 stem：按 §2.5 去重后缀 ` (1)`、` (2)`……（作用于 stem，扩展名保留）。

### 2.5 文件名净化与去重（冻结规则）

对齐上游 `clean_from_chars_not_for_filename` + `get_portable_filename` + `get_unique_export_stem`：

1. `/`、`\` → `-`。
2. `*` `?` `:` `<` `>` `|` `"` 以及 `\n`、`\r` 直接删除。
3. 首尾空白裁剪；空格 → `_`。
4. 控制字符 `< 0x20` 与 `0x7F` 删除；尾部 `.`、空格逐个删除。
5. 空结果 → `_`。
6. Windows 保留设备名 `CON`/`PRN`/`AUX`/`NUL`/`COM1..9`/`LPT1..9`（大小写不敏感，`.` 截断前比较）→ 前缀 `_`（如 `_CON.txt`）。
7. 去重键：Unicode 规范化（NFC）+ 大小写折叠；同名 file 槽与 folder 槽都登记。冲突时追加 ` (1)`、` (2)`……。实测：`dup.txt`、`Dup (1).txt`。
8. 长度上限：stem ≤ `MAX_FILE_NAME_LEN = 142` 字节（扣除扩展名）；路径长度上限 Linux 4095；超限按字节截断（UTF-8 边界对齐，不截断到续字节中部）；`keep_tail` 语义为保留尾部、截断开头（与上游一致）。
- 其余 Unicode 字符原样保留，不做音译、不转义、不转 ASCII。

### 2.6 不产出的东西

- 无 `index.html`、无目录清单、无书签文件、无资源（图片/嵌入文件）副本、无 `.txt` 以外的附属文件。

## 3. 内容渲染规则

### 3.1 遍历顺序与单文件拼接

- 节点按树的前序（preorder）遍历：先自身，再依次递归各子节点（对齐上游 `f_traverseFunc`）。
- 单文件形态：节点正文依次追加到同一串文本，节点之间以 §3.4 的尾部双换行衔接；无节点分隔标题之外的装饰线。

### 3.2 节点标题行（`include_node_name == true`）

- 形如 `#` × `(1 + depth)` + 一个空格 + 节点名 + `\n`。
- `depth`：顶层节点 = 0 → 1 个 `#`；一层子节点 = 1 → `##`；两层 = `###`。实测样例：
  - `# йцукенгшщз`、`# b`、`# e`；
  - `## c`、`## sh`、`## py`；
  - `### html`、`### xml`。
- 节点名按模型原值输出，不净化（净化只作用于文件名，§2.5）。
- `include_node_name == false` 时不输出标题行。

### 3.3 正文槽拼接（对应上游 `selection_export_to_txt`）

- 以节点锚定对象的 `char_offset` 切分拼接串：先输出 `[start, offset)` 的纯文本槽，再按锚点类型输出 §4 的锚点文本，`start = offset`，直到最后一个锚点结束后输出剩余槽。
- 纯文本槽 = IR 中各 `TextSpan.text` 按块/跨度顺序拼接；段落换行按 T1.4 规范化后的字面量 `\n` 保留（`richtext-markup.md` §1.4）。
- 字符样式（粗体/斜体/下划线/删除线/前景色/背景色/字号/等宽/缩进/上标下标）在 txt 中**全部丢弃**，只保留文本字符。
- 链接：只输出链接的显示文本；目标 URL / 节点 id / 节点锚点 / 文件夹 / 文件路径一律不写入 txt。上游 `check_link_target` 的链接 tooltip 替换分支仅用于 GUI 选中文本导出，CLI/全树导出路径不启用（`check_link_target = false`）。
- 脚注 token `[^...]`（KD-09）未结构化，按原文文本原样输出。

### 3.4 节点尾部

- 每个节点正文结束后追加两个 `\n`（上游 `str::repeat(CHAR_NEWLINE, 2)`）。
- 空节点（无文本、无锚点）：标题行（若启用）+ 两个 `\n`。

### 3.5 共享节点

- 共享节点（`shared_master_id = Some(master)`）导出时使用自身节点名/节点 id 生成文件名与标题行，但正文与锚点按 master 节点内容渲染（`core-model.md` §2.2）。实测：`e_10.txt` 标题 `# e`，正文与 master `e_5` 一致。

### 3.6 其他节点字段

- `tags`、`is_readonly`、`custom_icon_id`、`timestamps`、书签序列、排除搜索标志：均不进入 txt。

## 4. 锚定对象渲染细则

锚点按 `char_offset` 非降序遍历；同 offset 保持读入源顺序（`core-model.md` §4.1）。

| 锚点类型 | txt 输出 | 上游来源 |
| --- | --- | --- |
| `CodeBox` | `\n` + hRule + `\n` + 代码框纯文本 + `\n` + hRule + `\n` | `get_codebox_plain`（ct_export2txt.cc:210） |
| `TableHeavy` / `TableLight` | `\n` + 矩阵逐行：`| 单元格 | 单元格 |`，每行末尾 `\n` | `get_table_plain`（ct_export2txt.cc:195） |
| `ImageLatex` | `\n` + hRule + `\n` + LaTeX 文本 + `\n` + hRule + `\n` | `get_latex_plain`（ct_export2txt.cc:218） |
| `ImagePng` | 不输出任何文本（静默跳过） | 上游循环仅处理 table/codebox/latex |
| `ImageAnchor` | 不输出任何文本（静默跳过） | 同上 |
| `ImageEmbFile` | 不输出任何文本（静默跳过） | 同上 |
| `Link`（transient） | 不输出文本 | 链接真值在 span `link` 属性，见 §3.3 |

### 4.1 表格矩阵

- 单元格文本：表格 XML 片段内各 `<cell>` 纯文本；单元格内富文本样式丢弃，只取文本。
- 行顺序：heavy/light 在存储片段中均把表头行放在**最后**（`ct_table.cc::_populate_xml_rows_cells`、`ct_table_light.cc::_populate_xml_rows_cells`）；渲染矩阵必须把最后一行作为表头提到最前，即输出顺序 `[最后一行, 第1行, 第2行, …]`。
- 空单元格 → 空字符串；空单元格在行内仍占一个 `|` 槽位。
- 行格式：`|` 前缀，之后每个单元格输出 ` ` + 单元格文本 + ` ` + `|`；行末 `\n`。实测：`| h1 | h2 |`、`| йцукенгшщз | 2 |`。
- 上游实测样例中两个表格之间存在一个单空格行（` $`）；该空白行为以参考 fixture `test.export.txt` 字节为准，B 对照固化；若 Rust 侧无法复现，记入 known-diffs 建议（§8）。

### 4.2 代码框

- 代码框文本按模型原值逐字输出（保留内部 `\n` 与前导空白）；语法高亮、行号、宽高、边框选项不渲染。
- 代码框文本尾部若已有换行，按上游 buffer 文本语义保留；B 以 fixture 字节比对为准。

### 4.3 LaTeX

- 若 LaTeX 文本包含 `\begin{document}` 与对应的 `\end{document}`，去掉首尾之间的包装（保留中间文本）；否则整体输出。
- 包装缺失时不补全 `$...$` 之类记号（实测 `$a^2+b^2=c^2$` 原样保留）。

### 4.4 水平分隔线（hRule）

- 冻结默认常量：`~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~`（33 个 `~`，`CtConst::HORIZONTAL_RULE_DEFAULT`）。
- 上游该值来自用户配置 `h_rule`；配置读取/覆盖不在本任务，转 T6.x 首选项集成。

## 5. 编码与物理格式

- 编码：UTF-8；不写 BOM（参考 fixture 首字节为 `23 20` = `# `，无 EF BB BF）。
- 换行：Linux 输出 LF（`\n`）；上游 `text_file_set_contents_add_cr_on_win` 仅在 Windows 把 `\n` 转 `\r\n`，v1 目标平台为 Linux（D2），Rust 侧一律 LF。
- 不写 CR、不写尾部分隔行以外的装饰行；文件末尾以节点尾部双换行结束。
- 文本内的 Unicode scalar 原样保留，不做 NFC/NFKC 归一化、不做换行符替换。

## 6. 规范化比对口径（验收）

### 6.1 比对层级

1. **文件清单**：相对路径集合必须与 oracle 完全一致（含根目录名、文件名、层级）。
2. **逐文件内容**：L2 验收以字节一致为目标；有 oracle 可用的固定 fixtures 要求字节一致。
3. 仅当存在上游 unavoidable 差异（如 §4.1 空格行、或 §8 登记项）时，才允许规范化比对；规范化规则须在任务报告/known-diffs 建议中逐项写明，不得隐式放宽。

### 6.2 规范化规则（仅用于已登记差异）

- 换行：两侧统一 LF（上游 Linux 本就是 LF，通常无需转换）。
- 尾空白：仅对已登记差异允许按行裁剪尾部空白；字节一致的 fixture 不裁剪。
- 禁止规范化：时间戳、临时路径、用户名、绝对路径（txt 产物中上游本就不含这些字段；H-04 路径归一化口径沿用）。
- 不比较：资源文件清单（txt 无资源副本）、文件 mtime、权限位。

### 6.3 Oracle 对照矩阵（2026-12-27 实测，oracle CherryTree 1.7.4）

| Fixture | 格式 | 节点数 | 目录形态文件数 | 单文件产物 | 实测一致性 |
| --- | --- | --- | --- | --- | --- |
| `test_документ.ctb` | ctb | 10（9 实体节点 + 1 共享节点 id 10 → master 5） | 10（`test_документ.ctb_TXT/`） | `test_документ.ctb.txt` | 单文件与 `test.export.txt` **字节一致**（sha256 `3529302f1487854e1d270b5125246f983a2f672aae955fb1c2efb4586c06bba1`） |
| `test_документ.ctd` | ctd | 10 | 10 | `test_документ.ctd.txt` | 单文件与 `test.export.txt` **字节一致** |
| `test_документ.ctx` | ctx，口令 `7zr` | 10 | 10 | `test_документ.ctx.txt` | 单文件与 `test.export.txt` **字节一致** |
| `test_документ.ctz` | ctz，口令 `7zr` | 10 | 10 | `test_документ.ctz.txt` | 单文件与 `test.export.txt` **字节一致** |
| `test_папка` | 多文件目录 | 10 | 10（`test_папка_TXT/`） | `test_папка.txt` | 单文件与 `test.export.txt` **字节一致** |
| `MULTI_NODE_TEST_FIXTURE.ctd` | ctd | 46 | 46 | `MULTI_NODE_TEST_FIXTURE.ctd.txt`（32 410 字节，46 个标题行） | 已跑通 exit 0；未对参考 fixture 逐字节比对（B 接入 oracle 后补对照） |
| `7zr.ctz` | ctz，口令 `7zr` | 1 | 1 | `7zr.ctz.txt` | 节点 `NodeName` / 正文 `NodeContent` |
| `mimetype_ctb.ctb` | ctb | 5 | 5 | — | 已跑通 exit 0 |
| `SourCherry` | 多文件目录 | 1 | 1（`ChatGPT_113.txt`） | — | 正文 `# ChatGPT\nPARSING ERROR\n\n`（KD-15 兜底节点） |

复现命令（仓库根，`CT_ORACLE_BIN` 可覆盖二进制路径）：

```bash
export PATH="$HOME/.cargo/bin:$PATH" CARGO_NET_OFFLINE=true
bash scripts/oracle/cherrytree.sh --export_to_txt_dir /tmp/ct-t32-dir-ctb crates/ct-testkit/fixtures/test_документ.ctb
bash scripts/oracle/cherrytree.sh --export_to_txt_dir /tmp/ct-t32-single --export_single_file crates/ct-testkit/fixtures/test_документ.ctb
bash scripts/oracle/cherrytree.sh --export_to_txt_dir /tmp/ct-t32-ctx --export_single_file --password 7zr crates/ct-testkit/fixtures/test_документ.ctx
```

## 7. 错误与边界行为对照

| 场景 | 上游行为（证据） | Rust 侧冻结口径 |
| --- | --- | --- |
| 源文档不存在/打不开 | `file_open` 失败后跳过导出；app 层捕获异常（ct_app.cc:590-607） | `export_txt_dir` 返回 `Io`/`Storage`；不产生半成品目录 |
| 写目标失败 | 收集失败路径，抛 `runtime_error`（ct_export2txt.cc:153-163） | 收集后返回 `WriteFailed`；报告只含已成功写入的文件 |
| 不可识别格式 | CLI 报错（ct_app.cc:420-423 为 duplicate 路径；导出路径同源判定） | `UnsupportedFormat` |
| 加密容器缺口令 | [O] 本沙箱 oracle 缺口令路径挂起（疑似对话框），未取得稳定退出码 | API 要求 `Some`；缺失按 `InvalidOption` 或由 crypt 加载器 `Storage` 报错，不挂起、不弹对话框 |
| 目标目录不可写 | 上游记 failed_paths 后抛错 | `Io`/`WriteFailed`，不删已存在数据 |
| 空文档（0 节点） | [O] 无 fixture 实测 | 单文件输出空串或仅目录；扁平/子目录形态产出空根目录；B 以合成 Document 单测固化，不 panic |

## 8. 已知差异与未决项

### 8.1 与既有 known-diffs 的衔接

- **KD-04（文件名消毒）**：本任务是 txt 落盘层，必须在写文件前执行 §2.5 净化，禁止直接把 `NodeData.name` 拼入路径；恶意/异常文件名不得造成路径穿越。
- **KD-05（double underline）/ KD-06（invisible 层级）**：样式在 txt 整体丢弃，上述信息损失不影响 txt 产物；不为此扩展 core。
- **KD-09（脚注 token）**：`[^...]` 按原文文本输出，不结构化。
- **KD-15（坏 XML 兜底）**：`PARSING ERROR` 文本按节点正文原样导出（SourCherry 已实测）。
- **H-04（绝对路径归一化）**：txt 产物不含源绝对路径；未来若出现链接路径字段，沿用路径归一化口径。

### 8.2 未决项（[O]，B/C 不得在规格中当作定论）

1. 缺口令打开 `.ctx`/`.ctz` 时上游 CLI 的退出码与 stderr 文案（沙箱内挂起，未取得稳定证据）；T3.6 对齐 CLI 时复核。
2. 空文档、单节点空节点、节点名全为净化字符的极端 fixture 行为，上游无现成样例；B 用合成 Document 单测固化 Rust 口径，与 oracle 的差异列入报告。
3. 表格之间单空格行（§4.1）的来源：上游参考 fixture 已固化该字节；若 Rust 表格提取无法复现，登记为已知差异并说明原因。
4. 配置 `h_rule` 自定义值：本任务冻结 33 个 `~`；T6.x 首选项集成后复核。
5. 上游 `get_unique_export_stem` 的 UTF-16 长度计量与 NFC 折叠细节：Rust 侧以字节/ Rust 规范化实现，单测覆盖保留字符、空格、Unicode 名称；极端超长名差异转后续版本。

### 8.3 禁止事项

- 不引入 baseline 外三方依赖；`ct-export` 现有 Cargo.toml（base64、ct-core、ct-format、ct-storage、quick-xml、sha2、thiserror；dev tempfile）应已够用。确需新依赖 → handoff 提报 A0/AH，不得自行改 `Cargo.toml`/`Cargo.lock`。
- 不改 `crates/ct-core/**`、`crates/ct-format/**`、`crates/ct-storage/**`、`crates/ct-testkit/**`、fixtures、`scripts/**`、`status.json`、`known-diffs.md`。
- 不实现 HTML/PDF/导入器逻辑；不把 GUI 控件逻辑逐行翻译到 Rust。

## 9. 对 B 实现与 C 审查的要点

- **B**：
  - 新增 `crates/ct-export/src/txt*.rs`；`lib.rs` 仅加 `pub mod txt;`（必要 re-export），不重构 crate。
  - 先实现纯 IR 入口 `export_txt_document`，再实现路径入口 `export_txt_dir` 的格式分派与错误打包。
  - 表格片段解析（表头行提前、单元格纯文本）放在 txt 模块内；可复用 `ct-format`/`quick-xml` 既有能力，不改其公共 API。
  - 测试：固定 fixtures 只读加载 + 合成 Document 单测；oracle 对照用系统临时目录（`tempfile`），oracle 不可用时跳过，不阻塞离线 `cargo test --offline --locked`。
- **C（独立审查）**：
  - 复核 §2.5 净化/去重/截断无路径穿越；§3.3 链接目标不外泄；§4 锚点类型无遗漏；错误类型满足 `Send + Sync + 'static` 且无 panic 路径。
  - 复核字节一致矩阵（§6.3）中已跑通 fixtures 的对照结果；未登记差异不得进入放行。

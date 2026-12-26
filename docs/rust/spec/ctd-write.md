# `.ctd` XML 写入规格（T2.2，v1.0，A 阶段冻结）

> 状态：**spec v1.0**（T2.2 A 阶段，2026-12-27）。本文件只冻结契约与规则，不含实现代码；B 阶段按本文件在 `crates/ct-storage/src/ctd/write*.rs` 实现。
> 上游基线：`giuspen/cherrytree` `master @ 1d4923ea`（v1.7.4 时代）；所有上游断言以仓库内 `git show master:src/ct/...` 取证。
> 共享契约：模型字段以 `core-model.md` v1.0 为准；读侧 XML 结构/归一化口径以 `ctd-schema.md` v1.0 为准；富文本渲染规则/属性顺序/转义/link 以 `richtext-markup.md` v1.0 为准；已知差异处置见 `known-diffs.md`。本规格不修改 `ct-core`/`ct-format`/读侧契约。

## 0. 范围、证据等级与边界

### 0.1 范围

- 输入：`ct_core::Document`（节点树 + 书签 + 锚定对象 + 富文本 IR）。
- 输出：单文件明文 `.ctd` UTF-8 XML 文档字符串，或经原子替换落盘到给定路径。
- 覆盖：`<cherrytree>` 根、`<bookmarks>`、节点递归树、`<rich_text>` 槽、`<codebox>`/`<table>`/`<encoded_png>` 锚定对象、`char_offset` 逆变换、共享节点、XML 转义、原子替换与错误矩阵。

### 0.2 不在本任务范围（边界）

- 不实现 `.ctb`（T2.1）、加密容器 `.ctx/.ctz`（T2.3）、多文件目录写出（T2.3）、备份/轮转（T2.5）、配置文件。
- 不写 `sha256sum` 多文件引用属性（T1.6/T2.3 边界；单文件内嵌 base64 除外）。
- 不修改读侧 `read.rs` 的行为与错误契约；写路径只读调用 `ct-core` 类型与 `ct-format::render_node_markup`。
- 不做编码恢复、坏 XML sanitize、文件路径消毒（KD-03/KD-04 边界）；不读取系统时钟（时间戳按模型原值写出）。
- 不做悬空 `node_id` 链接/书签目标的可达性修复（只校验树内结构，见 §7.2/§9）。

### 0.3 证据与复现命令

| 标记 | 来源 |
| --- | --- |
| [S] | 上游 `git show master:src/ct/ct_storage_xml.cc`（`save_treestore` 78–196、`_nodes_to_xml` 276–330、`node_to_xml` 392–444、`save_buffer_no_widgets_to_xml` 669–696、`table_to_xml` 836–866）；`src/ct/ct_codebox.cc::to_xml` 348–360；`src/ct/ct_image.cc`（`CtImagePng::to_xml` 139–163、`CtImageAnchor::to_xml` 284–293、`CtImageLatex::to_xml` 442–449、`CtImageEmbFile::to_xml` 912–954）；`src/ct/ct_const.h`（`APP_NAME`、`RICH_TEXT_ID`/`PLAIN_TEXT_ID`、`TAG_JUSTIFICATION`）；`src/ct/ct_treestore.cc::bookmarks_add` 1598–1605；`src/ct/ct_image.cc:412`（`LatexSpecialFilename = "__ct_special.tex"`）；`src/ct/ct_storage_control.cc` 保存入口（备份机制属 T2.5） |
| [H] | `ctd-schema.md` §1/§4/§4.4.1/§5/§6、`core-model.md` §3/§4/§5/§6、`richtext-markup.md` §6/§7、`known-diffs.md` KD-01/02/04/05/06/07/08 |
| [T] | fixtures：`test_документ.ctd`、`MULTI_NODE_TEST_FIXTURE.ctd`、`test_pdf_unicode_link.ctd`；oracle `scripts/oracle/cherrytree.sh`（CherryTree 1.7.4，2026-12-27 实测三份 fixtures HTML 导出与 MULTI_NODE TXT 导出均 exit 0，详见 §10.3.1） |

复现取证：

```bash
git show master:src/ct/ct_storage_xml.cc | sed -n '78,196p;276,330p;392,444p;669,696p;836,866p'
git show master:src/ct/ct_codebox.cc | sed -n '348,360p'
git show master:src/ct/ct_image.cc | sed -n '139,163p;284,293p;412p;442,449p;912,954p'
```

## 1. 冻结公开 API

### 1.1 模块与导出

- 模块：`ct_storage::ctd`（`mod.rs` 仅追加导出写 API；读 API 既有导出保持不变）。
- 允许的最小共享改动：`crates/ct-storage/Cargo.toml` 增加 `ct-format = { path = "../ct-format" }` 依赖边；`Cargo.lock` 仅同步本地 path 依赖边。

### 1.2 函数签名（冻结）

```rust
/// Render the whole document to a `.ctd` XML string (UTF-8, no BOM).
pub fn render_ctd(document: &Document) -> Result<String, CtdWriteError>;

/// Atomically save the document to `path` as a single-file `.ctd` XML.
/// Renders in memory first, then writes a same-directory temporary file,
/// flushes/syncs it, and renames it onto the target. On failure the original
/// target file (if any) is left byte-identical and the temp file is removed.
pub fn save_ctd(path: impl AsRef<Path>, document: &Document) -> Result<(), CtdWriteError>;
```

- `render_ctd` 是纯内存序列化，不触碰文件系统；`save_ctd` = `render_ctd` + §8 原子落盘。
- 内部辅助（槽渲染、锚点装配、转义、base64、临时文件清理）不进公开 API；如需单测访问，放 `pub(crate)`。
- 不提供按节点/区间导出的 API（上游 `CtExporting::CURRENT_NODE*` 属编辑器/导出层，不在本任务）。

### 1.3 错误类型契约（冻结）

```rust
#[derive(Debug, thiserror::Error)]
pub enum CtdWriteError {
    /// Filesystem failure while creating/writing/syncing/renaming the temp file.
    #[error("cannot write {path}: {source}")]
    Io { path: PathBuf, #[source] source: io::Error },

    /// Target path is unusable: empty path, parent missing or not a directory,
    /// or illegal path component.
    #[error("invalid path {path}: {reason}")]
    InvalidPath { path: PathBuf, reason: String },

    /// Document invariant violated: non-positive node id, duplicate id,
    /// shared master missing or cycle, anchor offset beyond plain text.
    #[error("invalid document: {0}")]
    InvalidDocument(String),

    /// Shared node `node_id` references a master absent from the tree.
    #[error("shared node {node_id} references missing master {master_id}")]
    MissingMaster { node_id: i64, master_id: i64 },

    /// Shared-master inheritance contains a cycle (self-loop included).
    #[error("shared node master cycle involving node {0}")]
    SharedMasterCycle(i64),

    /// Anchor offset exceeds the node's plain-text scalar length.
    #[error("node {node_id} anchor offset {offset} exceeds text length {text_len}")]
    InvalidAnchorOffset { node_id: i64, offset: usize, text_len: usize },

    /// Table payload is empty or has no `<row>`/`<cell>` (upstream 6fd65746 rejects these on read).
    #[error("node {node_id} offset {offset} has invalid table: {reason}")]
    InvalidTable { node_id: i64, offset: usize, reason: String },

    /// Persisted-only model element reached the writer (e.g. transient `Link` anchor),
    /// or a model field this storage backend cannot serialize.
    #[error("unsupported model element: {0}")]
    Unsupported(String),

    /// Illegal XML 1.0 control character in text/attribute (see §6.3).
    #[error("node {node_id} contains illegal control character U+{codepoint:04X}")]
    InvalidControlChar { node_id: i64, codepoint: u32 },

    /// `ct-core` tree invariant failure propagated from the model.
    #[error(transparent)]
    Core(#[from] ct_core::CoreError),
}
```

契约要求：

- `CtdWriteError: Debug + Display + Error + Send + Sync + 'static`；用 `thiserror` 派生；不 `panic!`、不 `unwrap`/`expect` 在不可信输入路径上。
- 错误消息只带诊断用 id/offset/短原因，不回显整段输入文本/blob。
- IO 错误保留 `#[source]` 链；路径按原始入参记录。
- 不新增其他公开错误变体；B 阶段若发现必须的新错误类别，先回 A0/A1 变更本规格，不擅自扩展。

## 2. XML 文档顶层结构

### 2.1 声明与编码

- 输出 UTF-8 文本，**不带 BOM**；首行固定 `<?xml version="1.0" encoding="UTF-8"?>`，后跟一个 `\n`。
- 行尾统一 `\n`（不写 `\r\n`）；缩进为两个空格层级，与上游 `write_to_file_formatted` 输出一致（[T] fixtures 实测）。
- 不写 DOCTYPE、注释、处理指令、XML 样式表引用。

### 2.2 根元素

- 根元素固定 `<cherrytree>`（无命名空间，对应上游 `CtConst::APP_NAME`）。
- 根下子元素顺序：先一个 `<bookmarks list="..."/>`（§5），再按树前序输出全部顶层 `<node>`；节点内部子元素顺序见 §3.1。
- 空文档（树无节点）：根下仅 `<bookmarks list=""/>`，即

```xml
<?xml version="1.0" encoding="UTF-8"?>
<cherrytree>
  <bookmarks list=""/>
</cherrytree>
```

### 2.3 节点递归与树遍历

- 从 `Document.tree.root_children` 开始深度优先前序遍历；兄弟顺序严格按 `children_of(parent)` 返回顺序（core `NodeTree` 不变量）。
- 每个节点输出一个 `<node>` 元素；其子 `<node>` 元素紧跟在该节点自身内容之后（上游 `_nodes_to_xml` 递归语义，`ct_storage_xml.cc:316–329`）。
- 节点 id 取 `NodeId` 原始值；写出前校验为正整数（`> 0`），否则 `InvalidDocument`。

## 3. `<node>` 元素

### 3.1 子元素顺序（冻结）

非共享节点（`master_id` 为 `None`/`0`）的 `<node>` 子元素顺序与上游 `node_to_xml`（`ct_storage_xml.cc:425–441`）一致：

1. 全部 `<rich_text>` 文本槽（按 `content.blocks` → 块内 `spans` 顺序，§4）；
2. 全部持久化锚定对象（`content.anchors` 模型顺序，§4.4 逆变换后依次装配 `<codebox>`/`<table>`/`<encoded_png>`）；
3. 子 `<node>` 元素（递归）。

共享节点（`master_id > 0`）不写文本槽与锚定对象，只写自身属性与子节点树（§3.3 与上游 `6f8bc0ca` 格式一致）。

### 3.2 节点属性全表（冻结）

属性顺序按上游 `node_to_xml` 写出顺序；KD-08 允许顺序语义等价，但 B 阶段按下表顺序输出以贴近上游。

| # | 属性名 | 来源字段 | 写出规则 | 缺省/省略规则 |
| --- | --- | --- | --- | --- |
| 1 | `unique_id` | `NodeId` | 正整数十进制字符串 | 必需，缺失/`<=0` → `InvalidDocument` |
| 2 | `master_id` | `NodeEntry.shared_master_id` | `Some(m)` → `m` 十进制；`None` → `"0"` | **始终写出**（含非共享节点 `master_id="0"`，[T] fixtures 实测） |
| 3 | `name` | `NodeData.name` | 原样字符串，XML 转义 | 仅非共享节点写出；空串 → `name=""` |
| 4 | `prog_lang` | `NodeData.syntax` | 原样字符串；`custom-colors`/`plain-text`/其他语言 token 不转换 | 仅非共享节点；空串 → `prog_lang=""` |
| 5 | `tags` | `NodeData.tags` | 原样字符串，转义 | 仅非共享；空串 → `tags=""` |
| 6 | `readonly` | `NodeData.is_readonly` | 布尔 → `"1"`/`"0"`（`std::to_string(bool)` 口径） | 仅非共享；始终写出 |
| 7 | `nosearch_me` | `NodeData.exclude_me_from_search` | `"1"`/`"0"` | 仅非共享；始终写出 |
| 8 | `nosearch_ch` | `NodeData.exclude_children_from_search` | `"1"`/`"0"` | 仅非共享；始终写出 |
| 9 | `custom_icon_id` | `NodeData.custom_icon_id: u32` | 十进制字符串（不写 `0x` 前缀） | 仅非共享；始终写出，`0` → `custom_icon_id="0"` |
| 10 | `is_bold` | `NodeData.is_bold` | `"1"`/`"0"` | 仅非共享；始终写出 |
| 11 | `is_italic` | `NodeData.is_italic` | `"1"`/`"0"` | 仅非共享；始终写出（旧版 `.ctd` 可缺，写出方按当前 master 全量写） |
| 12 | `is_underline` | `NodeData.is_underline` | `"1"`/`"0"` | 仅非共享；始终写出 |
| 13 | `is_strikethrough` | `NodeData.is_strikethrough` | `"1"`/`"0"` | 仅非共享；始终写出 |
| 14 | `foreground` | `NodeData.foreground_rgb24: Option<Rgb24>` | `Some(rgb)` → `Rgb24::to_hex_string()`（`#rrggbb`）；`None` → `foreground=""` | 仅非共享；始终写出属性 |
| 15 | `ts_creation` | `NodeData.ts_creation: i64` | 十进制 Unix 秒 | 仅非共享；始终写出，`0` 允许 |
| 16 | `ts_lastsave` | `NodeData.ts_last_save: i64` | 十进制 Unix 秒 | 仅非共享；始终写出，`0` 允许 |

说明：

- 节点级 `foreground` 是 24 位 `Rgb24`；12 位色串只存在于 `SpanStyle.foreground/background`（原样保留，§4.2），不经过本表归一化。
- 位域不在写出路径重新打包：直接写语义 bool/Option 字段；`is_ro_bits()/is_richtxt_bits()/level_bits()` 仅供读侧/canonical 使用，不反向展开。
- `prog_lang` 不做 `custom-colors`/`plain-text` 缺省回填；模型里是什么写什么。
- 时间戳不调用系统时钟；`ts_lastsave` 不被写路径刷新。

### 3.3 共享非主节点写法

- `shared_master_id = Some(m)` 且 `m > 0`：`<node>` 元素只写 `unique_id` 与 `master_id` 两个属性，**不写** §3.2 第 3–16 项任何数据属性，不写 `<rich_text>`/锚定对象子元素；元素可自闭合 `<node unique_id="9" master_id="2"/>`（[T] `MULTI_NODE_TEST_FIXTURE.ctd` node9 实测）。
- 共享节点在树上的自有子节点仍按 §2.3 递归写出为该 `<node>` 的子 `<node>`（上游 `_nodes_to_xml` 子节点循环不区分共享与否）；共享节点自身的 `data`/`content` 是读期 clone 产物，写出时不投影。
- 写出前校验：`m` 必须存在于树中，否则 `MissingMaster { node_id, master_id }`；共享链不得成环（含自指），否则 `SharedMasterCycle(node_id)`。校验沿 `shared_master_id` 追踪到非主节点，链深/环检测口径同读侧 `ctd-schema.md` §4.3。

## 4. 文本槽与锚定对象装配

### 4.1 富文本节点与纯文本节点的统一渲染

- 文本槽序列化复用 `ct_format::render_node_markup(&content)`（`richtext-markup.md` §6）：
  - 该函数返回带 `<?xml ...?>` 声明与 `<node>…</node>` 包装的完整 markup；写路径剥除声明行与 `<node>`/`</node>` 包装，只保留内部 `<rich_text>…</rich_text>` 槽序列。
  - 纯文本节点（`syntax != "custom-colors"`）同样走该函数：其单块无样式 span 渲染为裸 `<rich_text>文本</rich_text>`，与 [T] `test_документ.ctd` node1 实测一致。
- 空内容（`blocks` 为空）：不产出任何 `<rich_text>` 槽（上游空 buffer 不写槽）；不凭空插入空槽。
- 槽内文本原样保留（含 `\n`、空白、非 ASCII Unicode）；换行以字面量 `\n` 留在槽文本中，不拆成独立元素。
- `render_node_markup` 已负责：属性按 `TAG_PROPERTIES` 顺序、仅写非缺省项、`justification` 在块内每个槽重复写出、文本/属性转义（§6）。写路径不得二次重排属性或改写槽文本。

### 4.2 富文本样式回写口径（与 T1.4 冻结一致）

| `SpanStyle` 字段 | 写出属性 | 规则 |
| --- | --- | --- |
| `weight: Some(Heavy)` | `weight="heavy"` | `None` 省略 |
| `italic: true` | `style="italic"` | `false` 省略 |
| `underline: true` | `underline="single"` | `false` 省略；double 不承载（KD-05） |
| `strikethrough: true` | `strikethrough="true"` | `false` 省略；写侧统一 `"true"`（KD-07），不写 `"1"` |
| `invisible: true` | `invisible="true"` | `false` 省略；`h1..h6` 层级不承载（KD-06） |
| `scale: Some(s)` | `scale="<s.as_str()>"` | `h1..h6/small/sup/sub`；`None` 省略 |
| `indent: Some(n)` | `indent="<n>"` | 十进制，不带 `+`；`None` 省略 |
| `family: Some(Monospace)` | `family="monospace"` | `None` 省略 |
| `foreground: Some(s)` | `foreground="<原值>"` | 原始串原样，不解析/不归一化 12 位色 |
| `background: Some(s)` | `background="<原值>"` | 同上 |
| `link: Some(s)` | `link="<原始串>"` | 原样串，不做 `LinkTarget` 重编码、不补 `http://`（`richtext-markup.md` §7.5） |

### 4.3 锚定对象总装顺序与 offset 逆变换

- 节点内容先写全部 `<rich_text>` 槽（§4.1），再按 `content.anchors` 的模型顺序依次写持久化锚定对象；`anchors` 在模型中已按归一化 offset 稳定排序（同 offset 保源顺序，`core-model.md` §4.1），写路径不重排。
- **逆变换公式（冻结）**：对节点内第 `k` 个持久化锚定对象（0-based，按上述装配顺序），XML `char_offset = normalized_offset + k`。
  - 依据：`.ctd` 的 `char_offset` 是 GTK buffer offset，每个先前锚定 widget 占 1 个 buffer 字符；读侧归一化 `normalized = raw.saturating_sub(prior_anchors)`（`ctd-schema.md` §4.4.1），写出必须反向加回。
  - 校验：写出前每个对象的 `normalized_offset <= content.char_len()`；越界 → `InvalidAnchorOffset { node_id, offset: normalized, text_len }`。
  - 逆变换只加 widget 占位计数；`rich_text` 文本不改变 `k`。
  - 空槽/标题锚点不占用额外文本位置；`k` 只数实际写出的持久化锚定对象。`Link` 变体不持久化（§4.7），不计入 `k`。
- 锚定对象分类判定逆映射顺序与读侧严格对称（`ctd-schema.md` §4.4.3）：先 `ImageAnchor`（`anchor_name` 非空）→ `ImageLatex`（`filename == "__ct_special.tex"`）→ `ImageEmbFile`（`file_name` 非空）→ `ImagePng`。

### 4.4 `<codebox>`

元素：`<codebox>`，属性顺序与上游 `CtCodebox::to_xml`（`ct_codebox.cc:351–360`）一致：

| 属性 | 来源 | 写出规则 |
| --- | --- | --- |
| `char_offset` | `CodeBox.char_offset` | 逆变换后十进制（§4.3） |
| `justification` | `CodeBox.justification` | `Justification::as_str()`（`left/center/right/fill`）；始终写出 |
| `frame_width` | `CodeBox.width: i32` | 十进制；模型已解析回退值，写路径不再补默认 |
| `frame_height` | `CodeBox.height: i32` | 十进制，同上 |
| `width_in_pixels` | `CodeBox.width_in_pixels` | `"1"`/`"0"` |
| `syntax_highlighting` | `CodeBox.syntax` | 原样串；空串写 `plain-text`（对齐读侧缺省） |
| `highlight_brackets` | `CodeBox.highlight_brackets` | `"1"`/`"0"` |
| `show_line_numbers` | `CodeBox.show_line_numbers` | `"1"`/`"0"` |

- 元素文本：`CodeBox.text` 原样写入，按 §6.1 文本转义；不做额外换行裁剪。
- 不写 `codebox` 的 buffer 占位/光标位置等瞬态信息。

### 4.5 `<table>`

元素：`<table>`，属性顺序与上游 `CtXmlHelper::table_to_xml`（`ct_storage_xml.cc:843–849`）一致：

| 属性 | 来源 | 写出规则 |
| --- | --- | --- |
| `char_offset` | `Table.char_offset` | 逆变换后十进制（§4.3） |
| `justification` | `Table.justification` | `as_str()`；始终写出 |
| `col_min` | `Table.col_min: i32` | 十进制 |
| `col_max` | `Table.col_max: i32` | 十进制 |
| `col_widths` | 从 `Table.text` 保留片段的原始 `<table>` 开标签提取 | CSV 十进制串；提取不到 → `col_widths=""` |
| `is_light` | 变体 `TableLight` | 仅轻量表写 `is_light="1"`；`TableHeavy` 省略该属性 |

- **内部内容保真**：`Table.text` 是读期保留的完整 `<table …>…</table>` 原始片段（`ctd-schema.md` §4.4.3）。写路径重建开标签后，`<row>`/`<cell>` 内部序列从该片段**逐字复制**（含实体、空白、换行），不重新解析单元格、不重建矩阵。
- **空表拒绝（KD-02）**：写出前对 `Table.text` 做最低限度结构检查——必须含至少一个 `<row>` 且该 row 内含至少一个 `<cell>`；片段为空/纯空白、无 row 或无 cell → `InvalidTable { node_id, offset, reason }`。上游 `6fd65746` 在读侧拒绝空表；写侧 `table_to_xml` 假设矩阵非空（`rows[0]` 直接解引用），本任务对齐该收紧口径，不产出原版打不开的空表。
- 结构化单元格访问/解析不属于本任务；`col_widths` 仅从保留片段回读，不拆分进 core 新字段。

### 4.6 `<encoded_png>` 四类

通用属性：`char_offset`（逆变换）、`justification`（`as_str()`，始终写出）。分类载荷：

#### 4.6.1 头锚点 `ImageAnchor`

| 属性/内容 | 规则 |
| --- | --- |
| `anchor` | `ImageAnchor.anchor_name` 原样写出（非空；不校验 `^h([1-6])-\d+$` 正则，非 header 名也照写） |
| `state` | `Collapsed` → `state="coll"`；`Expanded`/`None` → 省略 `state` |
| 元素文本 | 无（自闭合或空文本）；不写 blob/base64 |

证据：`CtImageAnchor::to_xml`（`ct_image.cc:284–293`）。

#### 4.6.2 PNG 图片 `ImagePng`

| 属性/内容 | 规则 |
| --- | --- |
| `link` | `ImagePng.link` 原样串；始终写出属性，空串 → `link=""` |
| 元素文本 | `png: Vec<u8>` 按标准字母表 base64 编码（无折行、无空白插入）；空 blob → 空文本节点 |

证据：`CtImagePng::to_xml`（`ct_image.cc:139–163`）。

#### 4.6.3 LaTeX 公式 `ImageLatex`

| 属性/内容 | 规则 |
| --- | --- |
| `filename` | 固定 `filename="__ct_special.tex"`（`CtImageLatex::LatexSpecialFilename`，`ct_image.cc:412`） |
| 元素文本 | `latex: String` 源码原样写入，按 §6.1 转义；**不做 base64** |

#### 4.6.4 嵌入文件 `ImageEmbFile`

| 属性/内容 | 规则 |
| --- | --- |
| `filename` | `EmbeddedFile.file_name` 原样写出；**存储层不调用 `sanitize_filename`、不剥离目录分隔符/`..`**（KD-04，消毒归提取/导出/UI 落盘层） |
| `time` | `EmbeddedFile.time: i64` 十进制 Unix 秒；始终写出，`0` 允许 |
| 元素文本 | `blob: Vec<u8>` 标准 base64（无折行）；空 blob → 空文本节点 |

证据：`CtImageEmbFile::to_xml`（`ct_image.cc:912–954`）。

### 4.7 不持久化的对象

- `AnchoredObject::Link(LinkObject)` 是 transient 视图（`core-model.md` §5.3），不得序列化为 `<encoded_png>` 或任何元素；若模型 anchors 中出现 `Link` → `Unsupported("transient link anchor must not be persisted")`。持久链接只存在于 `SpanStyle.link`（§4.2）。
- 未知/未来新增锚定变体到达写路径 → `Unsupported`，不静默丢弃。

## 5. 书签

- 根下始终输出**一个** `<bookmarks>` 元素，位于全部 `<node>` 之前（上游 `save_treestore` 先写 bookmarks，`ct_storage_xml.cc:134–136`）。
- `list` 属性：按 `Document.bookmarks` **存储顺序**（文件序，非 canonical 排序）取每个 `Bookmark.node_id`，十进制后以 `,` 连接；空列表 → `list=""`。
- 不做去重重排（读侧已去重保序；写侧保留 Vec 顺序）；不校验书签节点是否存在于树中（对齐上游 `bookmarks_add` 不校验悬空 id，`ctd-schema.md` §4.5）。
- `Bookmark.sequence` 不落 XML（上游 XML 书签只有 id 列表；sequence 由读侧按出现顺序 1-based 派生）。
- 非法/非正书签 id 到达写路径 → `InvalidDocument`（防御性；正常 core 构造不会产生）。

## 6. 转义、编码与特殊字符

### 6.1 元素文本转义

复用 `ct-format` 文本转义口径（`richtext-markup.md` §6.4）：

- `&` → `&amp;`，`<` → `&lt;`，`>` → `&gt;`。
- 其余字符原样（UTF-8 不转实体）；`\n`、`\r`、`\t` 在文本节点保持字面量，不编码为数字字符引用。

适用范围：`<rich_text>` 槽文本、`<codebox>` 文本、`<table>` 内部复制的 `<row>/<cell>` 文本、LaTeX 源码、PNG/embfile base64 文本（base64 字母表本身不含需转义字符）。

### 6.2 属性值转义

- `&` → `&amp;`，`<` → `&lt;`，`>` → `&gt;`，`"` → `&quot;`。
- `\n` → `&#10;`，`\r` → `&#13;`，`\t` → `&#9;`；其余字符原样。
- 属性值用双引号包裹；不转义 `'`（上游/读侧口径一致）。

### 6.3 非法控制字符

- XML 1.0 合法字符除外的 C0 控制字符（`U+0000..U+0008`、`U+000B`、`U+000C`、`U+000E..U+001F`、`U+007F`）出现在任何文本或属性值中 → `InvalidControlChar { node_id, codepoint }`；不静默剥离、不替换为 U+FFFD。
- 节点级无所属文本的错误（如书签）`node_id` 填 `0`。

### 6.4 base64 口径

- 标准字母表（`+`/`/`，`=` 填充），输出单行、不含任何 ASCII 空白；与读侧 `general_purpose::STANDARD` 严格解码对称（`ctd-schema.md` §4.4.3）。
- 不做 URL-safe 转换、不自动补/删 `=`。

## 7. 写前校验与错误矩阵

### 7.1 校验顺序

`render_ctd` 在内存中按下列顺序校验，任一失败立即返回对应错误，不产出半成品 XML：

1. 树遍历可达性：节点 id 正整数；树内无重复 id（core 不变量；防御性重复检查 → `InvalidDocument`）。
2. 共享链解析：沿 `shared_master_id` 追踪，缺失 → `MissingMaster`；成环 → `SharedMasterCycle`。
3. 锚点偏移：每个持久化锚 `normalized_offset <= content.char_len()` → 否则 `InvalidAnchorOffset`。
4. 表结构：`Table.text` 含有效 row/cell → 否则 `InvalidTable`。
5. 持久化类别：无 `Link`/未知变体 → 否则 `Unsupported`。
6. 控制字符扫描（§6.3）。

### 7.2 错误矩阵

| 场景 | 错误变体 | 说明 |
| --- | --- | --- |
| 目标路径为空、父目录不存在/非目录、非法路径组件 | `InvalidPath` | 落盘前判定；`render_ctd` 不涉及 |
| 临时文件创建/写/flush/sync/rename 失败 | `Io { path, source }` | `path` 为目标路径或临时文件路径；保留源错误 |
| 节点 id `<= 0` 或树内重复 id | `InvalidDocument` | 含诊断 id |
| 共享主节点缺失 | `MissingMaster` | 字段同读侧口径 |
| 共享链成环/自指 | `SharedMasterCycle` | 字段同读侧口径 |
| 锚点归一化 offset 越界 | `InvalidAnchorOffset` | `offset` 为归一化值，`text_len` 为纯文本 scalar 长 |
| 空表/无 row/无 cell | `InvalidTable` | KD-02 写侧收紧 |
| transient `Link` 或未知锚定变体 | `Unsupported` | 不静默丢弃 |
| 非法 XML 控制字符 | `InvalidControlChar` | §6.3 |
| core 树操作失败 | `Core(#[from])` | 透传 `ct_core::CoreError` |

### 7.3 不 panic 约束

- 所有数组/切片索引、整数转换、base64 编码路径对不可信输入不得 `panic`；错误走 §7.2 变体。
- 不引入 `unsafe`；不新增 baseline 外三方依赖（`base64`/`quick-xml`/`tempfile`/`thiserror` 均为既有依赖）。

## 8. 原子替换落盘（`save_ctd`）

### 8.1 流程（冻结）

1. `render_ctd(document)` 得到完整 XML 字符串（先序列化，后碰磁盘）。
2. 解析 `path` 父目录：相对路径相对当前工作目录；父目录必须存在且为目录，否则 `InvalidPath`。
3. 在**目标同目录**创建临时文件（`tempfile` 既有依赖；前缀 `.ctd-`、后缀 `.tmp`，文件名不覆盖用户既有文件）。
4. 写入 XML 字节（UTF-8，无 BOM）→ `flush` → `sync_all`（落盘保证）。
5. `rename` 原子替换目标路径（同文件系统；Unix `rename` 语义覆盖已存在目标）。
6. 成功后关闭临时文件句柄；不保留 `-journal`/临时残留。

### 8.2 失败语义

- 渲染失败：不创建任何文件。
- 临时文件创建之后的任一失败（写/flush/sync/rename）：删除临时文件后返回对应 `Io`/`InvalidPath` 错误；**原目标文件字节保持不变**（未对原文件句柄做过写入）。
- 不做备份复制、不写 `~`/`.before` 轮转文件（T2.5 范围）；不修改目标目录内其他文件。
- 目标路径所在目录只读/不可写：rename 或临时文件创建失败 → `Io`，原文件不动。

## 9. 已知差异写侧处置（KD 登记）

| 编号 | 差异 | 写侧处置结论 |
| --- | --- | --- |
| KD-01 | 上游 `7fb5f99b` 遇重复 `unique_id` 自动改号；Rust 读侧报 `DuplicateNodeId` | 写侧**不自动改号**：core 树构造保证 id 唯一，写出前防御性检查重复 → `InvalidDocument`；不在写路径静默重排 id。与读侧只读安全口径一致；若未来需导入含重复 id 的外部文档，另立导入任务处理 |
| KD-02 | 上游 `6fd65746` 读侧拒绝空 `<table>`；Rust 读侧保留原文 | 写侧拒绝空表（无 row 或无 cell）→ `InvalidTable`（§4.5/§7.2）；不产出原版解析阶段会拒绝的表。结构化校验只做 row/cell 存在性，不解析单元格内容 |
| KD-04 | 读期保留 `filename` 原文，不做 `sanitize_filename` | 写侧同样**原样写出** `file_name`（§4.6.4），不消毒、不 basename；路径穿越防护归提取/导出/UI 落盘层（T3.x/T5.x），本任务不越界 |
| KD-05 | `SpanStyle.underline` 为 bool，仅承载 single；上游 XML 可写 `single`/`double` | 写侧 `true` → `underline="single"`；double 信息在 core v1.0 即已损失，写路径不伪造 double。登记备查；是否扩展 core 由 AH/A0 决策，不在 T2.2 改 core |
| KD-06 | `SpanStyle.invisible` 为 bool；上游 `invisible="h1"..h6"` 另承载折叠标题层级 | 写侧 `true` → `invisible="true"`（§4.2），不输出 `h1..h6` 原值；层级信息损失登记备查，同 KD-05 升级路径 |
| KD-07 | 读侧额外接受大小写不敏感 `"1"` 为 strike；上游 GUI 仅精确 `"true"` | 写侧统一输出 `strikethrough="true"`（§4.2），不写 `"1"`；保证原版可识别 |
| KD-08 | 上游属性顺序由 `unordered_map` 哈希迭代决定；本规格固定 canonical 顺序 | 写侧按 §3.2/§4.4–4.6 固定顺序输出；解析侧顺序不敏感，验收以语义 round-trip 为准，不要求与上游原件逐字节同序 |

补充：KD-03（非 UTF-8/坏 XML 恢复）不涉及写侧——写出恒为合法 UTF-8/XML；KD-09 脚注标记按原文文本回写，无特殊写路径。

## 10. 测试向量与 oracle 互读策略

### 10.1 单元测试矩阵（B 阶段，命名 `ctd_write_*`）

1. **fixture 往返语义相等**：三份 fixtures 各自 `load_ctd` → `save_ctd` 到临时目录 → 再 `load_ctd`，按 canonical 口径（`ctd-schema.md` §5）语义相等：节点树/书签/共享节点/富文本纯文本/锚点类别/offset（归一化后）/blob 字节与 SHA-256/文件名/时间/链接，`difference_count == 0`。
2. **合成文档覆盖**：
   - 多层节点层级与兄弟顺序；
   - 富文本：全部样式属性（weight/italic/underline/strike/scale 六档+small/sup/sub/indent/family/foreground/background/link 四类前缀）、块级 justification、空槽、Unicode（俄文/中文/空格/换行）；
   - 锚定对象：codebox（多 syntax/尺寸/标志位）、heavy table、light table、PNG、header anchor（collapsed/expanded/非 header 名）、LaTeX、embfile（含非 ASCII 文件名、空 blob、time=0）；
   - 同节点多锚点，验证逆变换 `raw = normalized + k` 与同 offset 保序；
   - 共享节点（master 在前/在后、链式共享、带子节点）；
   - 多条书签、空书签列表；空文档。
3. **XML 结构断言**：声明无 BOM、根 `<cherrytree>`、`<bookmarks>` 在节点前、节点属性全集与缺省省略规则、自闭合共享节点、转义（`& < > "`、属性内 `\n \r \t` 数字引用）、base64 单行、无 `sha256sum`/`Link` 元素残留。
4. **offset 逆变换向量**：对照 `ctd-schema.md` §4.4.1 实测数据（`test_документ.ctd` node5 raw 28/39/49/51/61/79/98 → normalized 28/38/47/48/57/74/92；写出 raw 还原为原值；`MULTI_NODE` node2 raw 18/28/38 → normalized 18/27/36）。
5. **原子失败**：目标父目录不存在、只读目录、注入临时文件写失败/rename 失败 → 原文件字节不变、临时文件已清理、返回对应错误变体；不 panic。
6. **负向校验**：重复 id、悬空共享 master、共享环、越界锚点 offset、空表、transient Link、非法控制字符 → 命中 §7.2 对应错误变体。
7. **读侧不回归**：既有 `ctd_read_*` 与 ct-testkit 全量 compare 保持 exact（10 fixtures zero diff）。

### 10.2 验收命令（预期 exit 0）

```bash
export PATH="$HOME/.cargo/bin:$PATH" CARGO_NET_OFFLINE=true
cargo test -p ct-storage ctd_write --offline --locked
cargo test -p ct-storage --offline --locked
cargo run -p ct-testkit --offline --locked -- compare
cargo run -p ct-testkit --offline --locked -- compare --with-timestamps
bash scripts/check.sh
```

### 10.3 原版 oracle 互读

#### 10.3.1 环境与 CLI（2026-12-27 实测）

- oracle 二进制：`CherryTree 1.7.4`（与上游基线 `1d4923ea` 同版本）；封装 `scripts/oracle/cherrytree.sh`，二进制路径可用环境变量 `CT_ORACLE_BIN` 覆盖（工作树 `out/` 不入库时指向仓库外已构建产物）。无显示环境时封装自动 `xvfb-run`。
- 实测 `--help` 可用导出选项：`-x/--export_to_html_dir <dir>`、`-t/--export_to_txt_dir <dir>`、`-p/--export_to_pdf_dir <dir>`、`-w/--export_overwrite`、`-s/--export_single_file`；`-P/--password` 用于加密文档（T2.3 范围，本任务 `.ctd` 不使用）；`-i/--node-id`、`-n/--node`、`-a/--anchor` 选择节点/锚点。
- 实测基线（未写代码前，对既有 fixtures 跑通）：

| 命令 | 输入 | 结果 |
| --- | --- | --- |
| `cherrytree.sh --export_to_html_dir <dir> --export_overwrite test_документ.ctd` | `test_документ.ctd` | exit 0；产出 `<dir>/test_документ.ctd_HTML/index.html` + 逐节点 HTML + `images/`（PNG/锚点 SVG）+ `EmbeddedFiles/`（嵌入文件原文） |
| `… --export_to_html_dir … MULTI_NODE_TEST_FIXTURE.ctd` | 同上 | exit 0；51 个导出文件；共享节点（`master_id=2` 的 node9）按 master 内容克隆出现在导出树 |
| `… --export_to_html_dir … test_pdf_unicode_link.ctd` | 同上 | exit 0；Unicode 文件名链接节点正常导出 |
| `… --export_to_txt_dir … MULTI_NODE_TEST_FIXTURE.ctd` | 同上 | exit 0；`<dir>/MULTI_NODE_TEST_FIXTURE.ctd_TXT/*.txt` 45 个文本节点文件 |

- 环境已知告警（不阻断验收，记录备查）：`config.cfg missing`、AT-SPI DBus 缺失警告为无害提示；环境缺 `dvipng` 时 LaTeX 公式栅格化记 `system(dvipng …) returned 32512` 错误日志，但导出进程仍 exit 0——LaTeX 公式图片可能缺渲染图，互读验收以文档可读、节点/文本/嵌入文件/图片在为准，不以公式位图存在性为准。

#### 10.3.2 T2.2 验收步骤

1. 取 `test_документ.ctd`（或等价完整合成样例，含中文/俄文节点、图片/代码框/表格/嵌入文件/LaTeX/共享节点）经 `save_ctd` 写到临时目录，执行：

```bash
CT_ORACLE_BIN=<cherrytree 1.7.4 二进制> \
  bash scripts/oracle/cherrytree.sh --export_to_html_dir <tmp-out> --export_overwrite <written.ctd>
```

2. 验收：exit 0；导出目录非空、`index.html` 与逐节点 HTML/图片/嵌入文件齐全；记录命令、退出码、导出物清单（含文件数）到 `verify-T2.2.md`。原版若拒绝（非零退出）或丢内容，必须修复后重验，不得放行。
3. 互读只做读入/导出成功性与语义抽查；不要求导出 HTML 与原 fixture 逐字节一致。
4. 可选辅证：`--export_to_txt_dir` 导出纯文本，比对节点文本与 `plain_text()` 一致；`-P/--password`、PDF 导出不在本任务验收面。

## 11. 下游约束

### 11.1 给 T2.3（加密容器/多文件写出）

- 复用本文件 `render_ctd` 产出的单文件 XML 作为 `.ctx/.ctz` 包内文档体；多文件目录布局/`sha256sum` 命名由 T2.3 自行实现，本任务不写该属性。
- embfile `filename` 原样口径（KD-04）延续到打包层；打包落盘消毒责任在 T2.3/T3.x。
- 锚点 offset 逆变换公式（§4.3）与表/图片分类口径对 `.ctb`/多文件同样适用，字段映射差异见 `ctb-write.md`（T2.1）。

### 11.2 给 T2.4（往返属性测试）

- 往返律：`load_ctd(save_ctd(doc))` 与 `doc` 语义相等；`save_ctd(load_ctd(file))` 再读回与原文件 canonical 相等（KD-05/06 登记的信息损失除外）。
- 表内部片段逐字保真（§4.5）、base64 对称（§6.4）、书签保序（§5）、共享节点 clone 语义不重复计数（`ctd-schema.md` §5）是往返相等的前提。
- proptest 随机文档须遵守 core 不变量；越界/空表/transient Link 等负向用例按 §7.2 断言错误而非 panic。

### 11.3 给 T1.7/ct-testkit

- 写出的 XML 必须能被既有读侧 `parse_ctd_str` 直接解析；compare 真值侧保持独立 XML parser，不复用写路径序列化结果。
- canonical 升级到 span/样式级比较时，`render_node_markup` 输出与本规格 §4.2 口径为基准。

## 12. B 阶段实现注意事项（给实现者）

- 先复用 `ct-format::render_node_markup`，不要在 write.rs 重造样式属性表；剥 `<node>` 包装时保留内部槽原文，不要把渲染输出再喂回解析器。
- 锚点装配顺序：槽全部在前、锚点在后；`k` 只数持久化锚点；逆变换后再校验 `normalized <= char_len`（不是用变换后的 raw 校验文本长度）。
- 临时文件必须与目标同目录（跨目录 rename 不保证原子）；清理路径覆盖所有早返回分支。
- 节点属性空串也要写（`name=""`/`tags=""`/`foreground=""`/`link=""`/`col_widths=""`），与上游 `set_attribute` 恒写口径一致；bool 统一 `"1"`/`"0"`。
- 不读系统时钟、不做文件消毒、不写备份、不碰 `read.rs`。

## 13. C 阶段审查要点（给独立审查者）

- API 签名/错误变体是否与 §1 冻结一致；是否有未登记的公开项或新依赖/`unsafe`。
- XML 结构：声明/根/子元素顺序/共享节点自闭合/书签位置与 §2/§3/§5 一致。
- 属性全表：16 项节点属性、codebox 8 项、table 6 项、四类 encoded_png 属性与省略规则是否逐条落实；空串/bool/十进制/颜色格式正确。
- 逆变换：`raw = normalized + k`，`k` 序号口径、同 offset 保序、校验用归一化值；对照 §10.1-4 向量。
- 转义/base64/控制字符/空文档/空表/Link 排除口径与 §4.7/§6/§9 一致。
- 原子替换：同目录临时文件、flush/sync、rename 覆盖、失败清理与原文件不变；无备份残留。
- KD-01/02/04/05/06/07/08 处置是否按 §9 落实且未擅自扩展 core；测试矩阵覆盖 §10.1 全部类别；oracle 证据留存。
- 写域合规：未改 `ct-core`/`ct-format`/读侧/ fixtures/`scripts`/`status.json`/`known-diffs.md`。

# ct-core 核心文档模型契约（v1.0，T1.1 冻结）

> 状态：**frozen**（T1.1，2026-12-26）。写域 `crates/ct-core/**` 与本文档；冻结后仅 A0 可按变更流程修订（见 §9）。
> 范围：CherryTree `.ctb` / `.ctd` / 多文件语义的纯内存核心模型。**不含** SQLite/XML 编解码、富文本标记解析、文件 IO、系统时间、GUI 或 `unsafe`。

## 0. 证据等级与复现命令

| 标记 | 含义 | 本契约来源 |
| --- | --- | --- |
| [H] | 计划/上游文档证据 | `docs/rust/REIMPLEMENTATION_PLAN.md` §4、§10.2；上游 `src/ct/ct_treestore.h` |
| [S] | 上游源码证据 | `git show master:src/ct/ct_storage_sqlite.cc`、`ct_storage_xml.cc`、`ct_image.cc`、`ct_const.h` |
| [T] | 测试/fixture 实测 | `crates/ct-testkit/fixtures/test_документ.ctb`、`test_документ.ctd` |

复现上游字段/位域依据命令（仓库根目录）：

```bash
git show master:src/ct/ct_treestore.h | sed -n '35,60p'                  # CtNodeData 字段与类型
git show master:src/ct/ct_storage_sqlite.cc | sed -n '41,120p'           # 5 张表建表语句
git show master:src/ct/ct_storage_sqlite.cc | sed -n '472,500p'          # 位域解码
git show master:src/ct/ct_storage_sqlite.cc | sed -n '772,805p'          # 位域编码
git show master:src/ct/ct_storage_sqlite.cc | sed -n '557,625p'          # image 行 -> 4 类图片对象
git show master:src/ct/ct_storage_xml.cc | sed -n '400,500p'             # node XML 属性
git show master:src/ct/ct_storage_xml.cc | sed -n '680,860p'             # encoded_png/table/codebox 读取
git show master:src/ct/ct_image.cc | sed -n '282,320p;440,475p;910,985p' # anchor/latex/embfile 写出
git show master:src/ct/ct_misc_utils.cc | sed -n '1109,1120p'            # header anchor 名称：^h([1-6])-\d+$
```

fixture 位域实测（`test_документ.ctb`）：

```text
node1..3: is_ro=0, is_richtxt=0/1/0, level=0
node4:    is_ro=91, is_richtxt=133693447, level=0
node6/8/9: level=3 / 1 / 2
```

`is_richtxt=133693447 = (0xFF0000 << 3) | 0b111` → `is_rich=1, is_bold=1, foreground_set=1, foreground_rgb24=0xFF0000`，其余风格位为 0；`is_ro=91` → `is_readonly=1, custom_icon_id=45`。

## 1. 模块与导出

`ct-core` 模块与公开类型（全部在 `crates/ct-core/src/lib.rs` 重导出）：

| 模块 | 公开项 |
| --- | --- |
| `node_id` | `NodeId` |
| `error` | `CoreError` |
| `bits` | `IsRoBits`、`IsRichtxtBits`、`LevelBits`、`Rgb24` |
| `node` | `NodeData`、`RICH_TEXT_SYNTAX`、`PLAIN_TEXT_SYNTAX` |
| `anchor` | `Justification`、`AnchorKind`、`AnchorExpandedState`、`CodeBox`、`Table`、`ImagePng`、`ImageAnchor`、`ImageLatex`、`EmbeddedFile`、`LinkObject`、`AnchoredObject` |
| `content` | `Weight`、`TextScale`、`FontFamily`、`SpanStyle`、`TextSpan`、`Block`、`NodeContent` |
| `document` | `NodeEntry`、`NodeTree`、`Bookmark`、`Document`、`StorageKind` |

`ct-core` 依赖仅 `bitflags = "=2.13.2"`、`thiserror = "=2.0.24"`（均在计划 §3.1 已批准基线内，由 metadata baseline 提升到 `[workspace.dependencies]`）。禁止引入文件/时间/进程/网络/GUI crate，禁止 `unsafe`（`#![forbid(unsafe_code)]` + `scripts/check.sh` 守卫）。

## 2. `NodeId` 与节点树

### 2.1 `NodeId`

```rust
pub struct NodeId(i64);
pub const ROOT: Self = Self(0);
```

- 原始值与 SQLite/XML 的节点 id 一致（`node.node_id`、`children.node_id/father_id/master_id`、`bookmark.node_id`）。
- `NodeId(0)` 是**隐式根**：不存于 `NodeTree::nodes`，不可插入/移动/删除；顶层节点的父节点为 `NodeId::ROOT`，对应 SQLite `children.father_id = 0`。
- 真实节点 id 必须为正整数（`> 0`）。保留上游 `i64` 宽度，不做截断。
- `node_id` 的自动分配规则：`max(现存正 id) + 1`，空树从 `1` 开始（对应上游 `node_id_get` 的 max+1 行为）。

### 2.2 `NodeEntry`

```rust
pub struct NodeEntry {
    pub data: NodeData,
    pub content: NodeContent,
    pub shared_master_id: Option<NodeId>,
}
```

- `shared_master_id` 承载 `children.master_id`：上游 `NULL` 或 `0` → `None`；`> 0` → `Some(master_id)`。
- 共享节点（`Some(master)`）按上游语义：**其自身的 `data`/`content` 被忽略，显示/搜索使用 master 节点的数据**。存储读入层仍应把该行原始字段保留在 `data` 中以便无损回写/比对，不得在模型层丢弃或覆盖；消费方通过 `shared_master_id` 解析实际数据。
- `sequence` 与 `father_id` 不放进 `NodeEntry`：顺序由 `NodeTree` 的子列表位置表达，`sequence` 为 1-based 位置，读取时派生；写入时按位置生成 `children.sequence`。

### 2.3 `NodeTree` 操作与不变量

- 存储：`BTreeMap<NodeId, NodeSlot>`（`NodeSlot` 私有，含 `entry`、`parent`、`children: Vec<NodeId>`）+ `root_children: Vec<NodeId>`。
- 不变量：
  1. 任何子列表中的 id 必存在且只出现一次；每个真实节点恰有一个父节点。
  2. 根的子列表是顶层节点顺序；任意节点子树无环。
  3. `preorder()` 深度优先前序；`children_of()` 保持兄弟顺序；`sequence_of()` 返回 1-based 位置。
  4. 任何失败操作不改变树结构（先校验后变更）。
- 核心 API：

| API | 语义 |
| --- | --- |
| `new/len/is_empty/contains/get/get_mut/nodes/node_ids` | 查询；`contains(NodeId::ROOT)` 为 `false`（根是隐式的） |
| `next_node_id() -> NodeId` | `max+1`，最小为 1 |
| `children_of(parent) -> Result<&[NodeId], CoreError>` | `parent` 可为 `ROOT` |
| `parent_of(id) -> Result<NodeId, CoreError>` | 顶层节点返回 `ROOT`；对 `ROOT` 返回 `RootNotMutable` |
| `sequence_of(id) -> Result<i64, CoreError>` | 1-based 兄弟序号 |
| `insert_child(parent, index, id, entry)` | 在显式位置插入已知 id；`index` 可取 `0..=len`（`len` 为插入前长度） |
| `append_child(parent, id, entry)` | 追加到末尾 |
| `create_node(parent, data, content) -> Result<NodeId>` | 自动分配 id 并追加 |
| `create_node_at(parent, index, data, content) -> Result<NodeId>` | 自动分配 id 并插入指定位置 |
| `move_node(id, new_parent, index)` | 移动到新父节点/同父重排；`index` 为**先从旧父节点摘除后**目标子列表中的插入位置（`0..=detach 后目标 len`）；禁止移到自身或后代（`WouldCreateCycle`） |
| `remove_subtree(id) -> Result<Vec<NodeId>>` | 摘除节点及整个子树，返回前序被删 id 列表；不可删 `ROOT` |

### 2.4 `CoreError`

| 变体 | 触发条件 |
| --- | --- |
| `NodeNotFound(NodeId)` | 查询/父节点/移动目标/移除目标不存在 |
| `DuplicateNodeId(NodeId)` | `insert_child`/`append_child` 指定 id 已存在 |
| `InvalidNodeId(NodeId)` | id `<= 0`（`0` 为保留根）或向 `parent_of/sequence_of/remove_subtree/move_node` 传负 id |
| `WouldCreateCycle { node, new_parent }` | `move_node` 目标父节点为自身或后代 |
| `ChildIndexOutOfBounds { parent, index, len }` | 插入/移动索引超出允许范围 |
| `RootNotMutable` | 试图移动/删除根，或对根调用 `parent_of`/`sequence_of` |

## 3. `NodeData` — 14 个语义元数据字段

字段定义直接来自上游 `CtNodeData`（`ct_treestore.h:35–58`）与 SQLite `node` 表的解码字段；`node_id` 作为树 key、`txt` 与 `has_*` 由 `NodeContent` 承载、`sharedNodesMasterId`/`sequence` 由 `NodeEntry`/树承载。

| # | 字段 | 类型 | SQLite `node` 列/解码 | XML `node` 属性 | 上游 `CtNodeData` |
| --- | --- | --- | --- | --- | --- |
| 1 | `name` | `String` | `name` | `name` | `name` |
| 2 | `syntax` | `String` | `syntax` | `prog_lang` | `syntax` |
| 3 | `tags` | `String` | `tags` | `tags` | `tags` |
| 4 | `is_readonly` | `bool` | `is_ro & 1` | `readonly`（`is_str_true`：`"1"`/`"true"`，不区分大小写） | `isReadOnly` |
| 5 | `custom_icon_id` | `u32` | `is_ro >> 1`（截断到 32 位，对齐 `guint32`） | `custom_icon_id`（十进制） | `customIconId` |
| 6 | `is_bold` | `bool` | `(is_richtxt >> 1) & 1` | `is_bold` | `isBold` |
| 7 | `is_italic` | `bool` | `(is_richtxt >> 27) & 1` | `is_italic` | `isItalic` |
| 8 | `is_underline` | `bool` | `(is_richtxt >> 28) & 1` | `is_underline` | `isUnderline` |
| 9 | `is_strikethrough` | `bool` | `(is_richtxt >> 29) & 1` | `is_strikethrough` | `isStrikethrough` |
| 10 | `exclude_me_from_search` | `bool` | `level & 1` | `nosearch_me` | `excludeMeFromSearch` |
| 11 | `exclude_children_from_search` | `bool` | `level & 2` | `nosearch_ch` | `excludeChildrenFromSearch` |
| 12 | `foreground_rgb24` | `Option<Rgb24>` | `foreground_set ? (is_richtxt >> 3) & 0xFFFFFF : None` | `foreground`（色串，见 §3.2） | `foregroundRgb24`（上游为字符串） |
| 13 | `ts_creation` | `i64` | `ts_creation` | `ts_creation`（十进制秒） | `tsCreation` |
| 14 | `ts_last_save` | `i64` | `ts_lastsave` | `ts_lastsave`（十进制秒） | `tsLastSave` |

补充约束：

- `RICH_TEXT_SYNTAX = "custom-colors"`，`PLAIN_TEXT_SYNTAX = "plain-text"`；`NodeData::is_rich_text()` 只等价于 `syntax == "custom-colors"`（对应上游 `get_node_is_rich_text()`）。
- SQLite `node.txt`、`has_codebox`、`has_table`、`has_image` 不进入 `NodeData`：`txt` 由 `NodeContent` 规范化表示（§4），`has_*` 可由 `NodeContent::has_codebox()/has_table()/has_image()` 派生（codebox / heavy+light table / 4 类图片对象；transient `Link` 不计入）。`has_*` 原列值仍由存储读入层保留在原始行/比对快照中，不由 core 编解码。
- XML 旧 `.ctd` 可能缺少 `is_italic`/`is_underline`/`is_strikethrough` 等属性：缺失按对应 `bool` 默认 `false`；XML 布尔属性按上游 `is_str_true` 解析（忽略大小写的 `"true"` 或 `"1"` 为真）、`foreground` 缺失为 `None`、时间戳缺失为 `0`（上游 `stoll_or_default`）。
- `timestamps` 均为 Unix 秒的 `i64`，core 不读取系统时钟；创建时间由调用方/编辑器事务层传入。
- `NodeData` 编码方法：`is_ro_bits()`、`is_richtxt_bits()`、`level_bits()`；解码方法：`apply_is_ro_bits()`、`apply_is_richtxt_bits()`、`apply_level_bits()`。`apply_is_richtxt_bits` **不修改 `syntax`**：读入时须先按 `is_richtxt & 1` 将 `syntax` 设为 `"custom-colors"`（若位为 1）否则按文件原 `syntax`（缺失时 `"plain-text"`），再应用标志位；写出时 rich 位只从 `syntax == "custom-colors"` 派生。

### 3.1 位域编码（冻结）

所有位域 `raw` 均为无符号整数视图；解码用 `from_bits_retain(raw)` 保留未知/保留位，重新编码用 `.bits()` 可按位还原。

#### `is_ro: u64`（SQLite INTEGER / XML 派生，不直接存储）

```text
bit:      63 ........................ 1 | 0
field:        custom_icon_id (u32 截断)  | is_readonly
raw = (u64::from(is_readonly)) | (u64::from(custom_icon_id) << 1)
is_readonly     = raw & 1
custom_icon_id  = (raw >> 1) as u32
```

#### `is_richtxt: u32`（SQLite INTEGER / XML 派生，不直接存储）

```text
bit: 31..30  29         28          27         26..3                2              1         0
     rsvd    strike     underline   italic     foreground_rgb24    fg_set         bold      is_rich
raw = is_rich
    | (is_bold << 1)
    | (fg_set << 2)
    | (rgb24 << 3)          # rgb24 <= 0xFFFFFF
    | (is_italic << 27)
    | (is_underline << 28)
    | (is_strikethrough << 29)
```

- `foreground_set` 与 RGB24 是独立语义：`fg_set=0` ⇒ `foreground_rgb24 = None`；`fg_set=1` 且 rgb=`0` ⇒ `Some(Rgb24(0))`（显式黑色）。
- 保留位（bit 30/31 及未使用高位）在读入→写回路径原样保留于 raw 层；语义 API 不解释它们。

#### `level: u32`（SQLite INTEGER / XML `nosearch_*` 派生）

```text
bit: 31........2 | 1                           | 0
     rsvd         | exclude_children_from_search | exclude_me_from_search
raw = (exclude_me as u32) | ((exclude_children as u32) << 1)
```

fixture 实测：`level=3` → 两者均排除；`level=1` → 仅 me；`level=2` → 仅 children（`test_документ.ctb` node6/8/9）。

### 3.2 颜色

- `Rgb24(u32)` 只接受 `0x000000..=0xFFFFFF`（`Rgb24::from_rgb24`）；`to_hex_string()` 输出 `#rrggbb`。
- `NodeData::foreground_rgb24` 是 24 位语义值；XML `foreground` 可能是 12 位十六进制（如 fixture `#ffff00000000`，每通道 16 位）。存储层在 XML ↔ `Rgb24` 时按上游 `CtRgbUtil` 规则取高 8 位/规范化；`SpanStyle.foreground/background` 则保留原始字符串（见 §4.2），避免 12 位色在规范化 IR 往返中丢失。

## 4. `NodeContent` — 块、字符 span 与锚定对象

### 4.1 总体结构

```rust
pub struct NodeContent {
    pub blocks: Vec<Block>,          // 有序段落/行块
    pub anchors: Vec<AnchoredObject>,// 有序锚定对象
}
pub struct Block {
    pub justification: Option<Justification>, // None = 上游默认 left
    pub spans: Vec<TextSpan>,
}
pub struct TextSpan {
    pub text: String,      // UTF-8，原样保留（不做 Unicode 归一化/换行转换）
    pub style: SpanStyle,
}
```

- **字符偏移单位**：Unicode scalar（Rust `char`）个数，与上游 GTK `char_offset` / SQLite `offset` 一致；不是 UTF-8 字节数，也不是 UTF-16 code unit。`char_offset` 是锚定对象在节点全部 span 文本拼接串中的插入位置；`NodeContent::char_len()` 返回该拼接串的 scalar 长度。
- **顺序**：`blocks` 保持阅读顺序；`spans` 保持块内顺序；`anchors` 按 `char_offset` 非降序保存，同 offset 保持读入源顺序（稳定顺序）。存储读入层负责按 `offset ASC`（SQLite）/ XML 文档顺序归并 codebox/grid/image 到同一 `anchors` 列表。
- **纯文本节点**：`NodeContent::from_plain_text(text)` 生成单个无样式 `Block` + 一个无样式 `TextSpan`（空文本生成空 `blocks`）；`plain_text()` 直接拼接全部 span 文本。plain 节点的 `syntax != "custom-colors"`，内容不包含富文本标记（其 `txt` 即纯文本）。
- **富文本节点**（`syntax == "custom-colors"`）：SQLite `node.txt` 是 `<?xml ...?><node><rich_text ...>...</rich_text>...</node>` 文档，XML `.ctd` 也是同一子树；`ct-format`（T1.4）按 `docs/rust/spec/richtext-markup.md` 将 storage markup 解析为 `blocks/spans` 规范化 IR。core 契约只规定结果类型与不变量，不规定标记解析算法。
- **不变量**：`Block` 内不嵌入对象；所有 `anchors` 的 `char_offset <= char_len()`；block 文本拼接结果与节点可搜索文本一致（锚定控件位置不贡献字符）。相邻同一样式 span 是否合并由 T1.4 规范化规则决定（不得影响 `plain_text()` 与 `char_offset` 语义）。
- 派生标志：`has_codebox()`（存在 `CodeBox`）、`has_table()`（`TableHeavy`/`TableLight`）、`has_image()`（`ImagePng`/`ImageAnchor`/`ImageLatex`/`ImageEmbFile`）、`anchors_at(offset)`（精确定位查询）。

### 4.2 `SpanStyle` 字段映射

每个字段对应 `ct_const.h` 的 `TAG_PROPERTIES` 之一（`ct_const.h:136–160,238–250`）：

| 字段 | 类型 | 上游属性（`rich_text` XML） | 取值/缺省 |
| --- | --- | --- | --- |
| `weight` | `Option<Weight>` | `weight="heavy"` | `None`=常规；`Some(Weight::Heavy)`=粗体 |
| `italic` | `bool` | `style="italic"` | 缺省 `false` |
| `underline` | `bool` | `underline="single"` | 缺省 `false` |
| `strikethrough` | `bool` | `strikethrough="true"` | 缺省 `false` |
| `scale` | `Option<TextScale>` | `scale="h1".."h6"|"small"|"sup"|"sub"` | 缺省 `None` |
| `indent` | `Option<u32>` | `indent="1"|"2"|...` | 十进制整数；缺省 `None` |
| `family` | `Option<FontFamily>` | `family="monospace"` | 仅 `Monospace`；缺省 `None` |
| `foreground` | `Option<String>` | `foreground="#..."` | **原始属性串**（保留 12 位色，如 `#ffff00000000`） |
| `background` | `Option<String>` | `background="#..."` | **原始属性串**（如 `#e6e6e6e6fafa`） |
| `invisible` | `bool` | `invisible="true"` | 缺省 `false` |
| `link` | `Option<String>` | `link="webs ..."/"node N"/"fold <b64>"/"file <b64>"` | **原始属性串**；结构解析归 T1.4/搜索层 |

- **段落对齐**：上游 XML 把 `justification` 放在 `<rich_text>` 元素上；规范化 IR 将其提升到 `Block.justification`（`Option<Justification>`：`left`/`center`/`right`/`fill`，`None` 视同 `left`）。同一 block 内的 spans 共享该对齐。
- `SpanStyle::plain()` 即 `default()`（全部未设置）；`is_plain()` 判断是否全部缺省。
- `Weight`/`TextScale`/`FontFamily` 的 `as_str()/parse()` 为存储/解析层提供稳定 token（`scale` 覆盖 `h1..h6/small/sup/sub`）。
- **链接双重身份**：上游 `CtAnchWidgType::Link` 用于搜索/锚点遍历，但 `CtAnchWidgLink` 的 `to_sqlite/to_xml` 从不持久化；持久链接是富文本 `link` 属性。因此规范化模型中链接的**唯一真值**是 `SpanStyle::link: Option<String>`；`AnchoredObject::Link` 仅作为 transient 视图存在（§5.3）。

## 5. 锚定对象（`CtAnchWidgType` 8 类）

### 5.1 `AnchorKind`（8 类，一一对应）

```rust
pub enum AnchorKind { CodeBox, TableHeavy, TableLight, ImagePng, ImageAnchor, ImageLatex, ImageEmbFile, Link }
```

`as_str()` 诊断 token：`codebox`、`table_heavy`、`table_light`、`image_png`、`image_anchor`、`image_latex`、`image_emb_file`、`link`。

### 5.2 `AnchoredObject` 载荷与存储字段映射

公共投影：`kind()`、`char_offset()`、`justification()`、`set_char_offset()`、`set_justification()`、`is_persisted()`。
`char_offset` 对应 SQLite 各表 `offset` / XML `char_offset`；`justification` 对应 `justification` 属性，SQLite 空串/XML 缺失均按 `Justification::Left` 解码。
`Justification::as_str()/parse()` 使用 `left/center/right/fill`。

| `AnchoredObject` 变体 | 载荷结构体 | SQLite 来源与判定 | XML 元素/属性 | 字段映射 |
| --- | --- | --- | --- | --- |
| `CodeBox` | `CodeBox` | `codebox` 表（`node_id,offset,justification,txt,syntax,width,height,is_width_pix,do_highl_bra,do_show_linenum`） | `<codebox char_offset justification syntax_highlighting frame_width frame_height width_in_pixels highlight_brackets show_line_numbers>text</codebox>` | `text=txt`、`syntax=syntax`、`width/height`、`width_in_pixels=is_width_pix/width_in_pixels`、`highlight_brackets=do_highl_bra/highlight_brackets`、`show_line_numbers=do_show_linenum/show_line_numbers` |
| `TableHeavy` | `Table` | `grid` 表（`node_id,offset,justification,txt,col_min,col_max`），且 `txt` 中 `<table>` **无** `is_light="1"` | `<table char_offset justification col_min col_max col_widths>` 无 `is_light` | `text=txt`（完整 `<table ...>...</table>` XML 片段）、`col_min`、`col_max` |
| `TableLight` | `Table` | 同上，且 `txt` 中 `<table ... is_light="1">` | `<table ... is_light="1">` | 同上；`is_light` 由变体承载，不存 `Table` 内 |
| `ImagePng` | `ImagePng` | `image` 行：`anchor` 空 且 `filename` 空 | `<encoded_png char_offset justification link>base64-png</encoded_png>` | `png=blob`（XML base64 解码）、`link=link` |
| `ImageAnchor` | `ImageAnchor` | `image` 行：`anchor` 非空 | `<encoded_png char_offset justification anchor [state="coll"]/>` | `anchor_name=anchor`；`state` 见下 |
| `ImageLatex` | `ImageLatex` | `image` 行：`anchor` 空、`filename == "__ct_special.tex"` | `<encoded_png char_offset justification filename="__ct_special.tex">latex-text</encoded_png>` | `latex=blob` 的 UTF-8 文本（XML 文本节点） |
| `ImageEmbFile` | `EmbeddedFile` | `image` 行：`anchor` 空、`filename` 非空且 ≠ 特殊值 | `<encoded_png char_offset justification filename time>base64-raw</encoded_png>`（multifile 另见 `sha256sum`，T1.6） | `file_name=filename`、`blob=blob`、`time=time`（i64 Unix 秒） |
| `Link` | `LinkObject` | **不来自** image/grid/codebox 表；由富文本 `link` span 构造的 transient 视图（上游 `CtAnchWidgLink`） | 不序列化 | `target` = 原始 `link` 属性串；持久化真值仍在 `SpanStyle::link` |

图片行判定顺序（SQLite `_image_from_db`，**严格按此顺序**）：

1. `anchor != ""` → `ImageAnchor`；
2. 否则 `filename == "__ct_special.tex"` → `ImageLatex`；
3. 否则 `filename != ""` → `ImageEmbFile`；
4. 否则 → `ImagePng`。

`ImageAnchor.state`（`AnchorExpandedState::{None, Expanded, Collapsed}`）：

- 锚点名满足上游 header 正则 `^h([1-6])-\d+$`（`CtStrUtil::is_header_anchor_name`，`ct_misc_utils.cc:1109–1120`）时：
  - SQLite：`link` 含 `"state:coll"` → `Collapsed`；否则 → `Expanded`。
  - XML：`state="coll"` → `Collapsed`；否则 → `Expanded`。
- 不满足 header 模式 → `None`。
- 写出（T2.x）时：`Collapsed` 输出 SQLite `link="state:coll"` / XML `state="coll"`；`Expanded`（header）输出空字符串/省略属性；`None` 输出空字符串/省略属性。

`Table` 为保持 exact diff 与无损往返，`text` 字段**原样保存 `grid.txt` 的完整 XML 字符串**（含 `<?xml version...?>`、`col_widths`、`is_light`、`<row><cell>` 等）；结构化单元格解析不属于 T1.1。T1.2/T1.7 可直接以该字符串做原表/规范 dump 比对。

### 5.3 锚定对象不变量

- `NodeContent.anchors` 只存放 7 类持久化对象（`is_persisted() == true`）；`Link` 仅用于搜索/临时视图/类型系统完整性，不进入存储往返。
- 所有对象 `char_offset <= NodeContent::char_len()`；同 offset 多对象按输入源稳定顺序排列。
- `TableHeavy` 与 `TableLight` 共享 `Table` 载荷；二者区别只在变体（写出时决定是否带 `is_light="1"`）。
- 二进制字段（`ImagePng.png`、`EmbeddedFile.blob`）在 core 中为 `Vec<u8>`；canonical dump 用 `sha256` + `byte_len` 归一化，不在 core 层做哈希。

## 6. `Document`、书签与存储种类

```rust
pub struct Document {
    pub tree: NodeTree,
    pub bookmarks: Vec<Bookmark>,
    pub storage_kind: Option<StorageKind>,
}
pub struct Bookmark { pub node_id: NodeId, pub sequence: i64 }
```

- `storage_kind` 取值与 canonical token：`Ctb→"ctb"`、`Ctd→"ctd"`、`Ctx→"ctx"`、`Ctz→"ctz"`、`MultiFile→"multifile"`；`StorageKind::parse` 解析这 5 个精确 token（大小写敏感）；未知/未保存文档为 `None`。
- `bookmarks` 保留文件中出现的 `(node_id, sequence)` 条目；`sorted_bookmarks()` 返回按 `(node_id, sequence)` 升序的规范顺序（canonical-dump §3）。空 `.ctd`/多文件（无 bookmarks 表）按空 `Vec`。
- `Document::create_node()` 委托 `tree.create_node()`；`node()/node_mut()` 查询 `NodeEntry`。

## 7. 缺失/旧格式归一化（供 T1.2/T1.3 实现）

1. SQLite `NULL` 文本列：模型层按空字符串 `""` 处理（`safe_sqlite3_column_text` 语义）；canonical dump 阶段再区分 `null`/`""`（由存储读入层保留原始 NULL 标记，T1.2 记录）。
2. 缺省 `justification`：空串/缺失 → `Justification::Left`。
3. 缺省 `syntax`：`.ctd` 缺失 `prog_lang` 时由 T1.3 依据上游默认值补全；`.ctb` 读出空串保持空串，不擅自改写成 `plain-text`。`is_rich_text()` 仅在精确等于 `custom-colors` 时为真。
4. 旧 `.ctd` 缺 `is_italic`/`is_underline`/`is_strikethrough`：`false`；缺 `foreground`：`None`；缺时间戳：`0`。
5. `children.master_id` 为 `NULL`/`0` → `None`；`>0` → `Some(NodeId)`；`master_id` 指向的节点可能尚未读入，允许先设置后校验（树层不强制 master 存在）。
6. 共享节点的原始行字段保留在 `NodeEntry.data`/`content`，由消费者按 `shared_master_id` 覆写生效视图；写入时仍按上游规则写出原字段。

## 8. 下游任务接口约束（T1.2–T1.7 / T5.x）

- **T1.2 `.ctb` 只读**：按 `node` 表行顺序解码位域 → `apply_*_bits()`；先设 `syntax`；`node.txt` 纯文本/富文本分别填充 `NodeContent`（T1.2 可先保留原始文本或调用 T1.4 解析器，但须满足 §4 不变量）；`codebox/grid/image` 按 `offset ASC` 合并入 `anchors`（同一 offset 的稳定次序由读入层决定并写入报告）；`children` 用 `insert_child`/`move_node` 重建顺序，`sequence` 用节点在父列表中的位置表示；`bookmark` 填 `Document.bookmarks`。
- **T1.3 `.ctd` 只读**：节点属性 → `NodeData`；嵌套 `<node>` 顺序即子列表顺序；`<rich_text>`/`<codebox>`/`<table>`/`<encoded_png>` 分别落入 `blocks/spans` 与 `anchors`（XML 对象按文档顺序，offset 唯一性由 T1.3 校验）；`<bookmarks list="...">` 转 `Bookmark`。
- **T1.4 富文本标记**：storage markup → `Block`/`TextSpan`/`SpanStyle` 的 token 全表、split/merge 与规范化规则写入 `richtext-markup.md`；不得改变本契约类型字段含义。`SpanStyle.foreground/background/link` 保持原始串。
- **T1.7 比对 harness**：CanonicalDump 的 `storage_kind` 使用 §6 token；表/字段名以本文档为准；`storage_kind` 为 `None` 时 dump 由调用方指定来源类型。
- **T5.1 gpui-rich 映射**：`blocks/spans` 映射富文本样式；`anchors` 在渲染时按 `char_offset` 注入 inline/block 对象；`char_offset` 以 Unicode scalar 计数，映射到 gpui 字节索引时由 T5.1 做 scalar→byte 转换，不得改变 core 语义。

## 9. 变更控制

- 本契约 v1.0 于 2026-12-26 随 T1.1 提交冻结；`crates/ct-core/**` 与 `docs/rust/spec/core-model.md` 后续仅 A0 可改。
- 需要新增/重命名字段、改变位域布局、放宽错误语义或引入新依赖时：先写变更说明（原因、影响任务、追加 AU、是否破坏 T1.2–T1.7 输入）并经 AH 确认；不得由下游任务顺手改 core。
- 测试基线（随 `cargo test -p ct-core` 自动执行）：位域（`bits.rs` 9 tests，含 fixture node4 向量）、树操作（`document.rs` 10 tests）、锚定对象 8 类与可变投影（`anchor.rs` 5 tests）、内容/blocks/spans/has_*（`content.rs` 5 tests）、NodeData/NodeId（`node.rs` 5 tests、`node_id.rs` 1 test），共 35 tests。当前覆盖的最小验收向量：`is_ro=91 ↔ (true,45)`、`is_richtxt=133_693_447 ↔ (rich,bold,Some(0xFF0000),false,false,false)`、`level=3/1/2`、`TableHeavy/TableLight` 区分、`Link` transient 不持久化、cycle 拒绝与 remove 前序返回。

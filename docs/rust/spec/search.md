# ct-search 查找/替换规格（T3.1 v1.0，A 阶段冻结）

> 状态：**frozen spec draft**（T3.1 A 阶段，2026-12-27）。本文件冻结 `crates/ct-search` v1 的公开 API、查找/替换语义、offset 规则与行为用例矩阵；B 阶段按本规格实现，C 阶段按本规格复核。
> 上游基线：`giuspen/cherrytree` `master @ 1d4923ea`（v1.7.4），快照在 `out/oracle-src/src/ct/`。Rust 侧不调用、不链接、不翻译原版 C++，只以源码行为为规格来源。
> 上游是 GTK 交互式应用，其选择起点、迭代前进/后退、匹配结果对话框、状态栏进度、时间过滤等 GUI 状态不属于 headless 库边界；本规格只冻结可在纯内存 `Document` 上执行的语义。

## 0. 证据等级与复现命令

| 标记 | 含义 |
| --- | --- |
| [S] | 上游源码证据（`out/oracle-src/src/ct/ct_actions_find.cc`、`ct_types.h`、`ct_treestore.cc`、`ct_dialogs_find.cc`），行号见 §8 |
| [T] | Rust 侧 fixtures 实测（`crates/ct-testkit/fixtures/`） |
| [H] | 计划/既有规格约定（`REIMPLEMENTATION_PLAN.md` §10.4、`core-model.md`、`richtext-markup.md`） |
| [R] | 由规格推理或后续任务约定，尚无独立运行期证据 |

复现上游依据命令（仓库根目录）：

```bash
sed -n '407,433p' out/oracle-src/src/ct/ct_types.h        # CtSearchOptions 全字段与默认值
sed -n '405,544p' out/oracle-src/src/ct/ct_actions_find.cc  # 节点内容/名称标签匹配主流程
sed -n '622,678p' out/oracle-src/src/ct/ct_actions_find.cc  # _create_re_pattern：转义/整词/大小写/正则
sed -n '680,951p' out/oracle-src/src/ct/ct_actions_find.cc   # _find_pattern 与替换回调
sed -n '1265,1517p' out/oracle-src/src/ct/ct_actions_find.cc # 锚定对象内匹配
grep -n "masterId" out/oracle-src/src/ct/ct_treestore.cc    # 共享节点解析到 master
```

> 上游 CLI（`ct_app.cc`）不提供查找/替换入口；headless 层行为无法用原版 CLI 直接回放 [S]，本规格的行为向量以 Rust 单测固化，GUI 交互对齐留给 T5.11。

## 1. 范围与边界

### 1.1 v1 交付什么

- 纯内存库 `ct-search`：输入 `&ct_core::Document`，输出匹配列表或在 `&mut Document` 上执行替换；无文件 IO、无 GUI、无线程依赖、无 `unsafe`（crate 根保留 `#![forbid(unsafe_code)]`）。
- 查找覆盖：节点名、标签、节点正文（blocks/spans 纯文本）、代码框文本、表格原始文本、持久化链接目标、图片 PNG 链接目标、嵌入文件名、标题锚点名。
- 替换覆盖：节点名、正文文本、代码框文本、链接目标（Webs/Node 锚点部分）、图片 PNG 链接目标。

### 1.2 v1 明确不做（见 §5 上游选项映射表）

- 正则表达式模式、多词 AND/OR 组合、忽略变音符（accent insensitive）、创建/修改时间过滤、从选区/光标起迭代、前进/后退方向、结果分页与对话框。
- 表格单元格结构化查找/替换（`core-model.md` §5.2：`Table.text` 保持原始 XML，无单元格访问器）；文件/文件夹链接目标的字节级替换；标签替换；嵌入文件名/锚点名替换。
- 撤销/重做（T5.2）、持久化落盘（T2.x 存储层）、GUI 选区高亮（T5.11）。

### 1.3 既有契约约束（不可违反）

- offset 一律为 **Unicode scalar 个数**（`char` 计数），与 `core-model.md` §4.1 的 `char_offset` 语义一致；不是 UTF-8 字节数，不是 UTF-16 code unit [H]。
- 共享节点（`NodeEntry.shared_master_id = Some(id)`）的可见文本按 master 节点解析；master 不存在时回退自身原始字段（`core-model.md` §2.2、§7.5）[H]。
- 锚定对象不贡献正文字符；正文匹配只遍历 blocks/spans 的纯文本，锚点文本在各自字段内匹配 [H]。
- 不修改 `ct-core`、`ct-format`、`ct-storage`、fixtures、scripts、`status.json`、`known-diffs.md`。

## 2. 冻结公开 API（供 B 实现 / T5.11 接入）

> 以下类型签名、名称、默认值为冻结内容。B 不得在不加 A0 变更说明的情况下改名、改签名或新增公开类型。公开错误类型必须 `thiserror` 派生，满足 `Send + Sync + 'static'`，不 panic。

### 2.1 模块布局

```text
crates/ct-search/src/
  lib.rs        // crate 根：#![forbid(unsafe_code)]，重导出公开类型
  options.rs    // SearchOptions
  matching.rs   // MatchField / MatchLocation / SearchMatch / find_matches / count_matches
  replace.rs    // ReplaceReport / replace_one / replace_all
```

### 2.2 `SearchOptions`

```rust
/// Which node fields and comparison rules apply to a search.
/// Defaults mirror upstream `CtSearchOptions` defaults (ct_types.h:407-433).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchOptions {
    /// Match the node title. Upstream checkbox "Node Name and Tags" covers both
    /// name and tags; v1 splits them into two independent toggles.
    pub match_name: bool,
    /// Match the node tags string.
    pub match_tags: bool,
    /// Match the node body text (blocks/spans plain text).
    pub match_content: bool,
    /// Case-insensitive comparison. Upstream default: false (ct_types.h:419).
    pub match_case: bool,
    /// Require a word boundary on both sides of the match. Upstream default: false.
    pub whole_word: bool,
    /// Require a word boundary on the left side only. Upstream default: false.
    pub start_word: bool,
    /// Ignore the `exclude_me_from_search` / `exclude_children_from_search`
    /// bitfields. Upstream default: false (ct_types.h:422).
    pub override_exclusions: bool,
    /// Restrict the search to this node and its subtree. `None` = whole document.
    /// Mirrors upstream "Only Selected Node and Subnodes".
    pub scope_root: Option<NodeId>,
    /// Allow replacement in link targets (persistent span links and image PNG
    /// links). Upstream default: false (ct_types.h:432).
    pub replace_in_link_targets: bool,
}

impl Default for SearchOptions {
    // match_name: true, match_tags: true, match_content: true,
    // match_case: false, whole_word: false, start_word: false,
    // override_exclusions: false, scope_root: None,
    // replace_in_link_targets: false
}
```

### 2.3 匹配字段与位置

```rust
/// Which searchable upstream field produced a match.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MatchField {
    /// Node title (`NodeData.name`).
    NodeName,
    /// Node tags string (`NodeData.tags`).
    Tags,
    /// Visible body text (`NodeContent` blocks/spans plain text).
    Content,
    /// Code box body text (`AnchoredObject::CodeBox.text`).
    CodeBoxText,
    /// Raw table XML payload (`AnchoredObject::Table.text`); find-only in v1.
    TableRawText,
    /// Target of a persistent link stored in `SpanStyle.link`.
    LinkTarget,
    /// Target of an image PNG link (`ImagePng.link`).
    ImagePngLinkTarget,
    /// Embedded file name (`EmbeddedFile.file_name`); find-only in v1.
    EmbeddedFileName,
    /// Header anchor name (`ImageAnchor.anchor_name`); find-only in v1.
    ImageAnchorName,
}

/// Where a match lives inside the node.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MatchLocation {
    /// Metadata field (NodeName / Tags): no block/span coordinates.
    Metadata,
    /// Body text match: block index, span index inside the block, scalar
    /// offset inside that span's text.
    Content { block: usize, span: usize, span_start: usize },
    /// Anchored object match: index into `NodeContent.anchors`, plus optional
    /// table cell index (v1: always `None`, cell access deferred).
    Anchor { anchor_index: usize, cell_idx: Option<usize> },
}

/// One match produced by [`find_matches`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchMatch {
    /// Owning node id (resolved shared-master node keeps its own id).
    pub node_id: NodeId,
    /// Which field matched.
    pub field: MatchField,
    /// Scalar start offset within that field's text.
    pub start: usize,
    /// Scalar end offset (exclusive) within that field's text.
    pub end: usize,
    /// The matched substring, exactly as stored in the source field.
    pub matched_text: String,
    /// Match coordinates inside the node.
    pub location: MatchLocation,
    /// 1-based line number in the node body plain text (upstream `line_num`);
    /// `None` for metadata / anchored-object matches.
    pub line: Option<u32>,
}
```

### 2.4 查找函数

```rust
/// Find all matches of `query` in `document` per `options`.
///
/// Matches are returned in document preorder; within a node, body text matches
/// precede metadata matches (see §3.5). The list is deduplicated: a given
/// (node, field, location, range) appears at most once.
pub fn find_matches(
    document: &Document,
    query: &str,
    options: &SearchOptions,
) -> Result<Vec<SearchMatch>, SearchError>;

/// Number of matches, equivalent to `find_matches(...).map(|m| m.len())`,
/// implemented without materializing the full list.
pub fn count_matches(
    document: &Document,
    query: &str,
    options: &SearchOptions,
) -> Result<usize, SearchError>;
```

### 2.5 替换函数

```rust
/// Outcome of a replacement pass.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReplaceReport {
    /// Matches actually replaced.
    pub replaced: usize,
    /// Matches skipped because the node is read-only.
    pub skipped_readonly: usize,
    /// Matches skipped because the field is not replaceable in v1 (see §4.1).
    pub skipped_unsupported: usize,
}

/// Replace a single match previously returned by [`find_matches`].
///
/// The match is applied against the current document state; stale offsets
/// that no longer resolve return [`SearchError::MatchNotFound`].
pub fn replace_one(
    document: &mut Document,
    query: &str,
    replacement: &str,
    search_match: &SearchMatch,
    options: &SearchOptions,
) -> Result<ReplaceReport, SearchError>;

/// Replace every match of `query` in the document.
///
/// All matches are located first against a consistent snapshot, then applied
/// in reverse preorder / reverse offset order so earlier offsets stay valid
/// (see §4.4). Read-only nodes and v1-unsupported fields are counted as
/// skipped, not fatal errors.
pub fn replace_all(
    document: &mut Document,
    query: &str,
    replacement: &str,
    options: &SearchOptions,
) -> Result<ReplaceReport, SearchError>;
```

### 2.6 错误类型

```rust
#[derive(Debug, thiserror::Error)]
pub enum SearchError {
    /// Empty search query (upstream disables OK on empty entry,
    /// ct_dialogs_find.cc:137).
    #[error("empty search query")]
    EmptyQuery,

    /// `scope_root` does not exist in the document.
    #[error("scope root node not found: {0:?}")]
    InvalidScopeRoot(NodeId),

    /// The match passed to `replace_one` no longer resolves in the document.
    #[error("match not found in the current document")]
    MatchNotFound,

    /// Regular-expression mode is not supported in v1 (see §5).
    #[error("regular expression mode is not supported in v1")]
    RegexUnsupported,

    /// A deferred upstream option was supplied to a v1 entry point.
    #[error("deferred search option '{0}' is not supported in v1")]
    DeferredOption(&'static str),

    /// The target field cannot be replaced in v1 (see §4.1).
    #[error("replace is not supported for field {0:?}")]
    ReplaceUnsupported(MatchField),

    /// The node is read-only and must not be mutated.
    #[error("node is read-only: {0:?}")]
    NodeReadOnly(NodeId),

    /// The referenced anchored object index is out of range.
    #[error("anchored object index out of range: {0}")]
    AnchorIndexOutOfRange(usize),
}
```

> 错误变体只在上面列出的范围内；实现中不得通过 `panic!`/`unwrap` 处理非法输入。`SearchError` 不持有 `String` 之外的分配句柄，保证 `Send + Sync + 'static'`。

## 3. 查找语义

### 3.1 文档遍历与范围

- 遍历顺序为树**前序**（深度优先，兄弟节点按存储顺序），与 `NodeTree::preorder()` 一致 [H]。
- `scope_root = Some(id)`：只遍历该节点及其全部后代；`id` 不存在 → `SearchError::InvalidScopeRoot`。`scope_root = None`：整棵文档（不含隐式根 `NodeId::ROOT`，它没有 `NodeEntry`）。
- 共享节点：解析到 master 节点后，以 master 的 `name`/`tags`/`content` 作为可见文本；匹配行的 `node_id` 仍记原节点 id（上游行为：`get_node_name`/`get_node_tags` 内部解析 master，行标识仍挂当前节点）[S]。master id 悬空时回退自身原始字段（`core-model.md` §7.5）[H]。

### 3.2 排除位域

- `NodeData.exclude_me_from_search == true` 且 `override_exclusions == false`：跳过该节点的全部字段（名/标签/正文/锚点）[S: ct_actions_find.cc:426]。
- `NodeData.exclude_children_from_search == true` 且 `override_exclusions == false`：跳过该节点的整个后代子树，但节点自身仍参与匹配 [S: ct_actions_find.cc:460]。
- `override_exclusions == true`：两个位域都不参与过滤。
- 只读节点**照常参与匹配**；只在替换阶段跳过（§4.1）[S: ct_actions_find.cc:812, 850, 896]。

### 3.3 可匹配字段与文本来源

| MatchField | 文本来源 | v1 查找 | v1 替换 |
| --- | --- | --- | --- |
| `NodeName` | `NodeData.name` | 是 | 是 |
| `Tags` | `NodeData.tags` 原始串 | 是 | 否（上游亦不替换标签，§4.1） |
| `Content` | 全部 blocks/spans 的 `text` 拼接（`NodeContent::plain_text()`） | 是 | 是 |
| `CodeBoxText` | `CodeBox.text` | 是 | 是 |
| `TableRawText` | `Table.text`（原始 XML 片段） | 是 | 否（无单元格访问器） |
| `LinkTarget` | `SpanStyle.link` 解析后的目标串（Webs URL / Node 锚点 / File-Fold 路径） | 是 | 仅 Webs/Node 锚点 |
| `ImagePngLinkTarget` | `ImagePng.link` 解析后的目标串 | 是 | 仅 Webs/Node 锚点 |
| `EmbeddedFileName` | `EmbeddedFile.file_name` | 是 | 否 |
| `ImageAnchorName` | `ImageAnchor.anchor_name` | 是 | 否 |
| `ImageLatex` | 上游 `_check_pattern_in_object` 落到 `default` 分支，不匹配 [S: ct_actions_find.cc:1466] | 否 | 否 |

链接目标文本来源对齐上游 `CtLinkEntry::get_target_searchable()`：Webs → URL，File → 解码路径，Fold → 解码路径，Node → 锚点串（`ct_types.h` CtLinkEntry）。v1 复用 `ct_format::LinkTarget` 做解析/序列化（见 §7 依赖提报）。

### 3.4 匹配算法（v1 字面量模式）

- v1 只做**字面量子串匹配**：查询串中的 `.` `*` `?` `+` `()` `|` `\` 等字符按普通字符处理，不做正则解释（上游在 `reg_exp = false` 时先 `escape_string`，ct_actions_find.cc:654-660）[S]。
- **大小写**：`match_case = false` 时，两侧按 Unicode 小写化后比较（`char::to_lowercase()`）；`match_case = true` 时按完全相等比较。注意：Rust `to_lowercase` 与上游 GLib/ICU 大小写折叠在少数 Turkic / ligature 场景可能不同，登记 KD-S4 [R]。
- **整词边界**：词字符 = `c.is_alphanumeric() || c == '_'`。`whole_word = true`：匹配段左右两侧都必须不是词字符（文本段首/尾视为非词字符）；`start_word = true`：仅左侧要求边界。上游 `\b` 边界由 ICU/PCRE 判定，v1 词字符集合为近似实现，登记 KD-S4 [R]。
- **非重叠匹配**：在一个字段文本内，匹配成功后下一次扫描从 `end` 开始（不回溯）；因此 `"aaa"` 查 `"aa"` 只命中 `[0,2)`，不命中 `[1,3)` [R，对齐 Glib MatchInfo 非重叠语义 ct_actions_find.cc:702-714]。
- **空 query**：返回 `SearchError::EmptyQuery`，不产生任何匹配（上游对话框在空串时禁用 OK，ct_dialogs_find.cc:137）[S]。
- **跨块/跨节点**：正文匹配在单个节点的拼接纯文本内进行；不跨节点匹配；块之间的换行以 span 文本内的 `\n` 为准（`richtext-markup.md` §1.4）[H]。
- **多字节**：`matched_text` 为原始子串；`start/end` 为 scalar 偏移；实现内部做 scalar ↔ 字节换算时不得把字节偏移外泄到 API [H]。

### 3.5 节点内顺序与去重

- 同一节点内输出顺序：`Content` 正文匹配（按 block、span、offset 顺序）→ `CodeBoxText`/`TableRawText`/`LinkTarget`/`ImagePngLinkTarget`/`EmbeddedFileName`/`ImageAnchorName` 等锚点匹配（按 `anchors` 顺序）→ `NodeName` → `Tags`。该顺序对齐上游 `_parse_given_node_content`：先 `node_content`，后 `node_name_n_tags` [S: ct_actions_find.cc:427-452]。
- 去重：同一 `(node_id, field, location, start, end)` 只出现一次；同一 span 文本内查询可多次命中，按偏移递增。

### 3.6 标签字段的匹配口径

- 上游把 `node_name + " " + tags` 拼成一个串再匹配（`text_tags.empty()` 时只匹配 name，ct_actions_find.cc:511-519）[S]。v1 将名称与标签拆为两个独立字段分别匹配；由此产生的差异：跨 "name/标签" 分界空格的模式（如 name 结尾 "foo"、tags "bar"，查询 "foo bar"）v1 不会命中，登记 KD-S2 [R]。
- 标签串按原始内容匹配子串；v1 不按逗号拆成独立标签逐项匹配（上游亦未拆分，匹配的是整串）[S]。

## 4. 替换语义

### 4.1 可替换目标矩阵（v1）

| MatchField | v1 是否替换 | 规则 |
| --- | --- | --- |
| `NodeName` | 是 | 在 `NodeData.name` 内把查询的全部非重叠出现替换为替换串（字面量，无反向引用）；只读节点跳过 |
| `Content` | 是 | 按 §4.2 规则重建 span 文本与样式 |
| `CodeBoxText` | 是 | 在 `CodeBox.text` 内做子串替换 |
| `LinkTarget` | 部分 | `LinkTarget::Webs{ url }` / `Node{ anchor }` 替换目标串；`File/Fold`（解码字节）与 `Unknown` 原始串：v1 不替换，计 `skipped_unsupported` |
| `ImagePngLinkTarget` | 部分 | 同 `LinkTarget` 规则，写回 `ImagePng.link` |
| `Tags` | 否 | 上游 `_parse_node_name_n_tags_iter` 只 `set_node_name`，从不写回 tags [S: ct_actions_find.cc:531-535] |
| `TableRawText` | 否 | 无单元格访问器；保持原始 XML 不动 |
| `EmbeddedFileName` | 否 | 上游无对应替换回调 [S: ct_actions_find.cc:987-1079] |
| `ImageAnchorName` | 否 | 上游无对应替换回调 |

### 4.2 正文替换的 span 规则

输入：节点正文匹配 `[start, end)`（相对 `plain_text()` 的 scalar 偏移），替换串 `repl`。

1. **定位**：把 `plain_text()` 偏移映射到 `(block_idx, span_idx, span_start)`。映射失败 → `SearchError::MatchNotFound`。
2. **单 span 命中**（匹配完全落在同一个 span 内）：该 span 的 `text` 替换为 `pre + repl + post`；span 样式保持不变 [S 对齐 ct_actions_find.cc:936-945]。
3. **跨 span 命中**：
   - 首个受影响 span：保留其匹配前段 + `repl`；
   - 中间受影响 span：匹配范围内的文本删除（前段/后段为空则丢弃）；
   - 末个受影响 span：保留匹配后段；
   - 替换串 `repl` 的样式取**首个受影响 span** 的 `SpanStyle`。
   - 上游把匹配区间内出现过的全部 CT 标签去重后整体套用到替换文本（ct_actions_find.cc:905-945）；v1 无 span 标签合并能力，取首 span 样式为近似，登记 KD-S3 [R]。
4. **空替换串**：只删除匹配字符，不新建 span；删除后文本为空的 span 被剪枝；变空的 block 保留在 `blocks` 中（不删除 block 结构）。
5. **样式字段**：`weight/italic/underline/strikethrough/scale/indent/family/foreground/background/invisible/link` 均随所在 span 保留；跨 span 时 `link` 样式不跨 span 传播（替换文本落在首 span，沿用首 span 的 `link`）。
6. **多字节**：替换串按 scalar 长度参与 offset 增量；不得在字符边界中间切断 UTF-8。

### 4.3 锚定对象 offset 调整

正文替换引起长度变化后，节点内锚点的 `char_offset` 按以下规则调整（v1 冻结规则 [R]，对齐上游 Gtk buffer 中子锚点占一位字符的偏移簿记思路）：

- 记 `delta = repl.len_chars() - (end - start)`。
- 锚点 `char_offset > end`：整体平移 `delta`；
- 锚点 `char_offset <= end`：保持不变。
- 替换后必须保持不变量：所有锚点 `char_offset <= NodeContent.char_len()`（`core-model.md` §5.3）；若平移后越界，收敛到 `char_len()` 并在实现注释中记录。
- 锚点本身不因正文删除而移除；落在被删除区间内的锚点保留在原 offset（v1 不做锚点删除/重排）。
- 代码框/表格/图片锚点的内部文本替换不改变其在正文中的 `char_offset`。

### 4.4 `replace_all` 执行顺序与统计

- 先对当前文档完整求一次匹配快照（§3 规则），再应用替换。
- 应用顺序：反向前序（后处理的节点先替换），同一节点内按偏移从大到小；这样先应用的替换不改变后续尚未处理匹配的偏移 [S 思路对齐 ct_actions_find.cc:994-1005 的累积 delta 簿记]。
- 每个匹配的处理结果：
  - 成功替换 → `replaced += 1`；
  - 节点只读 → `skipped_readonly += 1`，不修改；
  - 字段 v1 不可替换（§4.1）→ `skipped_unsupported += 1`，不修改；
  - 已被前序替换改变到无法定位 → `MatchNotFound` 不计入成功，实现中作为内部跳过（不向上抛出）。
- `replace_one`：只处理传入的单个 `SearchMatch`；目标只读 → `NodeReadOnly`；不可替换字段 → `ReplaceUnsupported`；偏移无法解析 → `MatchNotFound`。
- 事务边界：v1 不提供事务/撤销；`replace_all` 中途出错时，已应用的替换不回滚（存储层持久化发生在后续任务）。错误只来自 §2.6 的错误类型。

### 4.5 链接目标替换规则

- 对带 `SpanStyle.link` 的 span，或 `ImagePng.link`：先用 `LinkTarget::parse(raw)` 解析；
  - `Webs{ url }`：替换 `url` 内的子串，`to_raw()` 序列化回写；
  - `Node{ anchor }`：替换 `anchor` 子串（`node_id` 不变）；
  - `File/Fold/Unknown`：本次不计替换，`skipped_unsupported`。
- `replace_in_link_targets = false` 时，链接目标与图片 PNG 链接目标**仍然参与查找**（上游仅在 `replace_active` 时跳过，ct_actions_find.cc:1313, 1351），但替换一律跳过 [S]。
- 回写后必须保证 `raw` 能被 `LinkTarget::parse` 再解析回同一已知变体（roundtrip 不变量）；序列化语义对齐 `ct-format/src/link.rs`。

## 5. 上游选项 → v1 状态映射

| 上游 `CtSearchOptions` 字段（ct_types.h:407-433） | v1 处理 | 说明 / 证据 |
| --- | --- | --- |
| `node_content` | 冻结为 `SearchOptions.match_content`（默认 true） | ct_actions_find.cc:427 |
| `node_name_n_tags` | 拆为 `match_name` + `match_tags`（默认 true） | ct_actions_find.cc:439；v1 拆分口径见 §3.6 |
| `match_case` | 冻结，`match_case` | ct_actions_find.cc:663-671 |
| `whole_word` | 冻结，`whole_word`；边界判定为近似实现 | ct_actions_find.cc:656-657 |
| `start_word` | 冻结，`start_word` | ct_actions_find.cc:658-659 |
| `override_exclusions` | 冻结，`override_exclusions` | ct_actions_find.cc:426, 460 |
| `only_sel_n_subnodes` | 映射为 `scope_root: Option<NodeId>` | ct_actions_find.cc:204, 263 |
| `replace_in_link_targets` | 冻结，`replace_in_link_targets` | ct_actions_find.cc:1313, 1351 |
| `reg_exp` | **v1 不支持**；调用方若设置该模式，入口返回 `RegexUnsupported` | ct_actions_find.cc:627-652, 661-677；基线无 regex crate（§7 提报） |
| `pMultipleWordsSearchType`（0 精确 / 1 AND / 2 OR） | **v1 不支持**，固定精确字面量；AND/OR 构造依赖正则前瞻/分支 | ct_actions_find.cc:628-652 |
| `accent_insensitive` | **v1 不支持**；变音符剥离映射表在上游 `ct_misc_utils.cc:1876` | ct_actions_find.cc:506-518, 624-626 |
| `direction_fw` | **v1 不支持**；`find_matches` 固定前序，后退迭代留给 T5.11 | ct_actions_find.cc:197-200, 716-735 |
| `all_firstsel_firstall`（全部 / 从选区 / 首个全树） | **v1 不支持**；无选区/光标状态 | ct_actions_find.cc:202-203, 560 |
| `iterative_dialog` | **v1 不支持**；GUI 状态 | ct_types.h:428 |
| `ts_cre_after/before`、`ts_mod_after/before` | **v1 不支持**；时间过滤留给后续任务 | ct_actions_find.cc:607-620 |
| `str_replace` 正则反向引用（`\1` 等） | **v1 不支持**；替换串按字面量写入 | ct_actions_find.cc:835, 903 |

## 6. 行为用例矩阵（供 B 单测 / C 复核）

> 每条向量给出：构造、操作、预期。偏移均为 Unicode scalar。测试文档构造用 `ct-core` 公开 API（`Document::create_node`、`NodeContent::from_plain_text`、手写 `Block/TextSpan/AnchoredObject`）；需要落盘 fixture 的集成测试可用 dev 依赖 `ct-storage` 的 `load_ctb`/`load_ctd`。期望匹配数与字段必须逐条断言。

### 6.1 字段命中与开关

| ID | 构造 | 操作 | 预期 |
| --- | --- | --- | --- |
| S-01 | 节点名 "Alpha", tags "alpha", 正文 "Alpha" | query "Alpha"，默认 options | 命中 3 条：NodeName、Content、（Tags 因大小写不敏感亦命中）；`match_name/match_tags/match_content` 均 true |
| S-02 | 节点名 "Alpha", 正文 "hello" | `match_name=false`，其余默认 | 无 NodeName 命中；Content 不命中（无匹配文本）→ 0 条 |
| S-03 | 节点 tags "urgent, todo"，正文无关 | `match_tags=true, match_name=false, match_content=false` | 命中 Tags "urgent"（子串）1 条；字段 `Tags`，location `Metadata` |
| S-04 | 节点正文两个 span："foo" + "bar" | `match_content=false` | 0 条 |
| S-05 | 节点名 "Alpha", tags "bravo", 正文 "charlie" | 三字段分别独立查询 "bravo" | 仅 Tags 命中 1 条 |
| S-06 | 两个节点：A 正文 "needle"，B 正文 "no hit" | 默认 find | 命中 1 条，`node_id` 为 A；前序顺序 |

### 6.2 大小写与边界

| ID | 构造 | 操作 | 预期 |
| --- | --- | --- | --- |
| S-07 | 正文 "CherryTree" | query "cherry"，`match_case=false` | 命中 Content `[0,6)` |
| S-08 | 正文 "CherryTree" | query "cherry"，`match_case=true` | 0 条 |
| S-09 | 正文 "Привет"（西里尔） | query "ПРИВЕТ"，`match_case=false` | 命中 1 条 |
| S-10 | 正文 "foo bar"，query "foo"，`whole_word=true` | 默认大小写 | 命中 `[0,3)`（左侧边界，右侧为空格） |
| S-11 | 正文 "foobar"，query "foo"，`whole_word=true` | — | 0 条（右侧是词字符） |
| S-12 | 正文 "foo-bar"，query "foo"，`whole_word=true` | — | 命中 `[0,3)`（`-` 非词字符） |
| S-13 | 正文 "中文 foo"，query "foo"，`whole_word=true` | — | 命中（前为空格） |
| S-14 | 正文 "emoji✅foo"，query "foo"，`start_word=true` | — | 按 v1 词字符集合（✅ 非词字符）命中 `[6,9)`；ICU `\b` 对 emoji 的判定可能不同，差异记 KD-S4 |
| S-15 | 正文 "foo bar"，query "bar"，`start_word=true` | — | 命中 `[4,7)`（左侧空格） |

### 6.3 空 query / 特殊字符 / 无命中

| ID | 构造 | 操作 | 预期 |
| --- | --- | --- | --- |
| S-16 | 任意文档 | query "" | `Err(EmptyQuery)` |
| S-17 | 正文 "a.b*c" | query "."，字面量模式 | 命中 `.` 所在 1 条，`matched_text = "."` |
| S-18 | 正文 "a*b" | query "*" | 命中 `*` 1 条，不当作正则量词 |
| S-19 | 正文 "hello" | query "xyz" | 0 条，`count_matches = 0` |
| S-20 | 节点正文为空（`NodeContent::default()`），name "x" | query "x" | 仅 NodeName 命中；Content 无命中 |

### 6.4 富文本跨 span、样式与多字节

| ID | 构造 | 操作 | 预期 |
| --- | --- | --- | --- |
| S-21 | 正文 span1 "ab"（粗体）+ span2 "cd"（常规），拼接 "abcd" | query "bc"，`whole_word=false` | 命中 Content 跨 span `[1,3)`；`location` 指向 span1 |
| S-22 | 承 S-21，replace_all "bc" → "X" | 替换后 | 拼接文本 "aXd"；X 沿用 span1 粗体样式；span2 前段删除后保留 "d" |
| S-23 | 单 span 正文 "abcde"（粗体） | 替换 "bc" → "XY" | 文本 "aXYde"；替换后 span 仍粗体 |
| S-24 | 正文 span "中文ABC" | query "ABC"，`match_case=false` | 命中 scalar `[2,5)`；`matched_text = "ABC"`；偏移非字节 |
| S-25 | 正文 "aaa" | query "aa" | 非重叠命中 1 条 `[0,2)`，不命中 `[1,3)` |
| S-26 | 正文 "ababab" | query "ab" | 命中 3 条：`[0,2)`、`[2,4)`、`[4,6)` |
| S-27 | 正文 span1 "foo"（带 link `webs http://a.com`），span2 "bar" | query "a.com" | 命中 LinkTarget 1 条；Content 不命中该子串 |

### 6.5 锚定对象

| ID | 构造 | 操作 | 预期 |
| --- | --- | --- | --- |
| S-28 | 节点含 CodeBox{ text: "fn main()" } | query "main" | 命中 CodeBoxText 1 条，`location = Anchor{ anchor_index, None }` |
| S-29 | 节点含 TableHeavy{ text: "<table>...alpha...</table>" } | query "alpha" | 命中 TableRawText 1 条（原始 XML 子串） |
| S-30 | 节点含 EmbeddedFile{ file_name: "report.pdf" } | query "report" | 命中 EmbeddedFileName 1 条 |
| S-31 | 节点含 ImageAnchor{ anchor_name: "h1-1" } | query "h1" | 命中 ImageAnchorName 1 条 |
| S-32 | 节点含 ImageLatex{ latex: "x^2" } | query "x" | 不命中（上游 default 分支跳过） |
| S-33 | 节点含 ImagePng{ link: "webs http://x.com/q" } | query "x.com" | 命中 ImagePngLinkTarget 1 条 |
| S-34 | CodeBox 文本 "alpha beta"，replace_all "alpha" → "omega" | 替换后 | CodeBox.text = "omega beta"；锚点 offset 不变 |

### 6.6 范围 / 排除 / 只读 / 共享

| ID | 构造 | 操作 | 预期 |
| --- | --- | --- | --- |
| S-35 | 节点 A（正文 "hit"）含子节点 B（正文 "hit"） | `scope_root = Some(A)` | A、B 都命中 2 条；scope_root 外节点不受影响 |
| S-36 | 节点 A `exclude_me_from_search=true`，正文 "hit" | 默认 options | A 及其字段全部不命中 |
| S-37 | 节点 A `exclude_children_from_search=true`，子 B 正文 "hit" | 默认 options | A 自身照常匹配；B 不命中 |
| S-38 | 承 S-37，`override_exclusions=true` | — | B 命中 |
| S-39 | 只读节点（`is_readonly=true`）正文 "hit" | find + replace_all | find 命中 1 条；replace_all 后 `skipped_readonly=1, replaced=0`，文本不变 |
| S-40 | 共享节点 X `shared_master_id = Some(M)`；M 名 "Master", 正文 "master body"；X 自身原始 name "Copy", content 空 | query "Master" / "master body" | X 按 M 命中 NodeName 与 Content；`node_id = X` |
| S-41 | `scope_root` 指向不存在 id | find_matches | `Err(InvalidScopeRoot(id))` |

### 6.7 替换结果与回算

| ID | 构造 | 操作 | 预期 |
| --- | --- | --- | --- |
| S-42 | 节点名 "alpha-alpha"，replace_all "alpha" → "omega" | 替换后 | name = "omega-omega"；`replaced=2` |
| S-43 | 正文 "abc"（单 span），替换 "ab" → "xyz"（变长） | 替换后 | 文本 "xyzc"；其后锚点 offset 按 delta +1 平移（§4.3） |
| S-44 | 正文 "abc"，替换 "abc" → "x"（变短） | 替换后 | 文本 "x"；锚点 offset 收敛不越界 |
| S-45 | 正文 "abc"，替换 "b" → ""（空） | 替换后 | 文本 "ac"；空 span 剪枝 |
| S-46 | 节点含 Webs 链接 span "webs http://a.com"，replace_all "a.com" → "b.com"，`replace_in_link_targets=true` | 替换后 | `SpanStyle.link = "webs http://b.com"`；roundtrip 解析回 Webs |
| S-47 | 承 S-46，`replace_in_link_targets=false` | replace_all | 链接命中计入匹配快照，但替换跳过并计 `skipped_unsupported=1`，链接 raw 不变 |
| S-48 | File 链接 span "file L2V0Yw=="（解码 "/etc"） | replace_all "etc" → "var" | v1 不替换 File/Fold 目标，`skipped_unsupported=1`，原始 raw 不变 |
| S-49 | 替换后再次 find | 承 S-43 文档，query 新串 | 能在替换后的文本上重新命中（替换结果可被再次搜索） |
| S-50 | 节点 tags "alpha"，replace_all "alpha" → "x" | — | tags 不变；`skipped_unsupported=1`（上游不替换标签） |

> 用例规模：50 条向量（字段/开关 6、大小写边界 9、空/特殊 5、富文本多字节 7、锚点 7、范围排除只读共享 7、替换回算 10）。B 必须实现全部 50 条向量；S-14、S-47 的口径以本规格 §3.4/§4.5 为准，C 复核时若与上游 GUI 实测冲突，登记 KD 后由 A0 裁决。

## 7. 依赖提报（A 阶段不改动 Cargo）

- 现有 `crates/ct-search/Cargo.toml`：`ct-core`（path）、`thiserror`；dev：`ct-storage`、`tempfile`。
- **提议新增 path 依赖**：`ct-format = { path = "../ct-format" }`，仅用于 `LinkTarget::parse/to_raw`（§4.5）。该依赖在基线 §3.1 既有 crate 集合内，无新三方许可证；B 阶段开工前由 A0 确认后并入 Cargo.toml/Cargo.lock。
- 若 A0 未批准该依赖：回退方案为 LinkTarget/ImagePngLinkTarget 字段按 raw 串做字面量子串匹配，替换该两个字段整体推迟到 T5.11，规格 §4.5 标注回退。
- 不引入：regex crate、gpui、rusqlite、quick-xml（除非 B 实现表格 raw 文本辅助需要，须单独提报）、任何 `unsafe`。

## 8. 证据索引（上游快照 file:line）

| 规格条目 | 证据位置 |
| --- | --- |
| 选项字段与默认值 | `ct_types.h:407-433`（`CtSearchOptions`）；`ct_types.h:71`（`CtMatchType`）；`ct_types.h:519`（`CtCurrFindType`） |
| 名称+标签拼接匹配、仅替换 name | `ct_actions_find.cc:505-519`（拼接）、`531-535`（set_node_name） |
| 排除位域跳过 | `ct_actions_find.cc:426`（exclude_me）、`460`（exclude_children） |
| 正文查找主流程 | `ct_actions_find.cc:547-572`、`680-793` |
| 正则构造 / 转义 / 整词 / 大小写 | `ct_actions_find.cc:622-678` |
| 多词 AND/OR 构造 | `ct_actions_find.cc:628-652` |
| 正文替换与标签保留 | `ct_actions_find.cc:893-951`（`f_match_replace_text_buffer`） |
| 锚点内替换回调集合 | `ct_actions_find.cc:987-1079`（all_matches）、`1107-1171`（单匹配） |
| 锚点内匹配分类 | `ct_actions_find.cc:1265-1469`（ImageEmbFile 1272、ImageAnchor 1292、ImagePng 1312、Link 1350、CodeBox 1385、Table 1419、default 1466） |
| 链接目标开关 | `ct_actions_find.cc:1313`（ImagePng）、`1351`（Link） |
| 时间过滤 | `ct_actions_find.cc:607-620` |
| 空 query 禁用 OK | `ct_dialogs_find.cc:137` |
| 对话框选项绑定 | `ct_dialogs_find.cc:208-338`、`458-497` |
| 共享节点解析到 master | `ct_treestore.cc:406-431`（name）、`444-460`（tags）、`115-122`（readonly）、`315-322`（exclude_me）、`347-354`（exclude_children） |
| 链接目标串来源 | `ct_types.h` `CtLinkEntry::get_target_searchable/set_target_searchable` |
| 链接解析/序列化对齐 | `crates/ct-format/src/link.rs`（既有实现，roundtrip 不变量） |

## 9. 建议登记的已知差异（提交 A0 复核后写入 `known-diffs.md`）

| 建议编号 | 条目 | 证据等级 | 处置建议 |
| --- | --- | --- | --- |
| KD-S1 | v1 不支持正则、多词 AND/OR、忽略变音符、时间过滤、方向/选区迭代、替换串反向引用 | [S] | 接受（M3 headless 边界）；T5.11 编辑器接入时按需补 |
| KD-S2 | 名称与标签拆为独立字段匹配；跨 "name+空格+tags" 分界的模式 v1 不命中 | [R] | 接受；语义影响小，后续若需要再对齐拼接匹配 |
| KD-S3 | 跨 span 替换沿用首 span 样式，不复用上游"区间标签并集套用到替换文本" | [R] | 接受；待 core 具备 span 标签合并能力后再对齐 |
| KD-S4 | Unicode 大小写折叠与词边界用 Rust `to_lowercase`/`is_alphanumeric` 近似，与 ICU/PCRE 边界可能存在边缘差异 | [R] | 接受；M6 全量对齐前补边界单测 |
| KD-S5 | 表格仅按原始 XML 文本查找，不支持单元格级查找/替换；File/Fold 链接目标不替换 | [S][R] | 接受；依赖结构化表格访问器，后续任务实现 |
| KD-S6 | 标签串、嵌入文件名、锚点名 v1 只查找不替换，与上游一致（上游本就不替换这些字段） | [S] | 接受（行为对齐，非差异，记录备查） |

## 10. 给 B 实现与 C 审查的要点

- **B**：先按 §2 冻结 API 建模块骨架；匹配算法（§3.4）与 span 映射是核心；§4.2/§4.3 是替换正确性关键；单测覆盖 §6 全部向量；不修改 ct-core/ct-format/storage/fixtures/scripts/status/known-diffs。
- **C1（正确性）**：逐条核对 §6 向量的字段、偏移、`matched_text`、location 与替换后文本/样式/锚点 offset；重点看跨 span 重建（S-22）、锚点平移（S-43/S-44）、只读跳过（S-39）、共享节点（S-40）。
- **C2（独立复核）**：核对错误类型覆盖 §2.6 全部分支、无 panic/unwrap、无 `unsafe`、依赖未越界、§9 差异已如实登记；API 签名与本规格 §2 一致，未私自加公开类型。

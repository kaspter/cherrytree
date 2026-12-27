# Editor Bridge 规格 — ct-core 节点内容 ↔ gpui-rich Document 双向映射（T5.1）

- 版本：v1.0（A 阶段冻结，2026-12-27）
- 任务：`REIMPLEMENTATION_PLAN.md` §10.6 T5.1（AU=2）
- 适用 crate：`crates/ct-editor`；不回渗 gpui 类型到 `ct-core`/`ct-format`
- 上游对照：CherryTree 节点 `rich_text` 内容（`NodeContent`：blocks + anchors）与 gpui-rich
  0.1.0-pre.3 `model::Document` 的块/内联对象模型
- 上游只读渲染管线：`crates/ct-editor/src/render/**`（T4.3）；本桥与该管线共用样式/表格解析
  纯函数，不复用其只读占位降级（截断 200 字符、占位 chip 等不进入桥接链路）

## 1. 范围与边界

### 1.1 桥接对象

桥接的真值对象是 `ct_core::NodeContent`（`blocks: Vec<Block>` + `anchors: Vec<AnchoredObject>`）。

- **纳入桥接**：段落/行块、字符 span 样式、标题层级、缩进、对齐、代码框、重/轻表格网格、
  PNG、Header Anchor、LaTeX、嵌文件、span 链接、换行（空块）、空节点。
- **不纳入桥接**：节点级 `NodeData` 基底样式（`is_bold/is_italic/...`、`foreground_rgb24`、
  节点名、语法类型、书签、树结构）——属 T5.x 事务/编辑器层职责；桥接两侧不承载节点基底，
  调用方（事务层）自行合并基底。
- **transient 对象**：`AnchoredObject::Link` 不持久化，桥接不映射；链接真值只在
  `SpanStyle.link`（`richtext-markup.md` §6）。

### 1.2 层间隔离

- 桥接模块位于 `crates/ct-editor/src/bridge*.rs`，pub 出口类型只引用 `ct_core` 结构与
  gpui-rich `Document` 本身；`ct-core`/`ct-format` 源码不改动，不引用 gpui-rich 类型。
- 纯解析逻辑复用 `render/style_map.rs`（`parse_color`、`object_link_style`、`heading_level`、
  `block_style`）与 `render/table_grid.rs`（`parse_table`）；桥接不复用 `render/builder.rs`
  的只读占位与截断路径。

### 1.3 公开契约

```rust
// crates/ct-editor/src/bridge.rs
pub fn core_to_rich(content: &NodeContent) -> RichDocument;
pub fn rich_to_core(document: &RichDocument) -> NodeContent;
```

- 两个函数均为纯函数（无进程、无网络、无全局状态、无 GPUI 视图装配），可在 headless 单测
  环境离线执行。
- 输入为未知/损坏数据时返回保守空结构或可解码子集，**禁止** `panic!`/`unwrap`/`expect`
  （生产路径）；容错口径见 §7。

## 2. 前向映射（core → rich）

### 2.1 块与段落

| core 事实 | gpui-rich 承载 | 备注 |
| --- | --- | --- |
| `Block.justification` | `BlockStyle.align` | Left/Center/Right/Fill ↔ TextAlign Left/Center/Right/Justify；`None` → Left |
| 普通段落 | `add_paragraph(content, style)` | 块 kind `paragraph` |
| 标题 `H1..H6`（块内 span `scale`） | 段落块 + `BlockStyle.named_style = StyleId::heading(level)`（与 T4.3 渲染路径一致，保留对齐/缩进；不使用 `add_heading`） | 取块内最高标题层级（`heading_level` 同 T4.3 口径）；反向从 `named_style` 读层级 |
| 缩进 `indent: Some(u32)` | `BlockStyle.indent_start_pt = level × INDENT_PT_PER_LEVEL` | 常量与 `render/style_map.rs` 一致（12.0 pt/层） |
| 空块（无 span 文本） | 保留空 `InlineContent` 段落 | 空节点最终至少一个空段落（同 T4.3 builder 口径） |

### 2.2 字符 span

| `SpanStyle` 字段 | `InlineStyle` 字段 | 映射口径 |
| --- | --- | --- |
| `weight = Some(Heavy)` | `weight = Some(FontWeight::BOLD)` | 其余权重无对应 |
| `italic` | `italic = Some(true)` | `false` → `None` |
| `underline` | `underline = Some(UnderlineKind::Solid)` | 仅 single 线；波浪线无对应 |
| `strikethrough` | `strikethrough = Some(true)` | |
| `family = Some(Monospace)` | `font_family = Some("monospace")` | 其他族名无对应 |
| `foreground` | `color` | 复用 `parse_color`；非法串 → `None`，不 panic |
| `background` | `background` | 同上 |
| `link` | `link = Some(LinkTarget { href, title: None })` | `LinkTarget::parse` 后 `to_raw()` 回规范串；链接色由 `link_color` 注入 `color`（仅当 span 未自设前景色） |
| `scale = Sup` | `baseline_shift = Superscript` | |
| `scale = Sub` | `baseline_shift = Subscript` | |
| `scale = Small` | `font_size_pt = BASE_FONT_PT × SMALL_SCALE` | 近似，见 KD-BR-02 |
| `scale = H1..H6` | 不在 span 层落值，由块层 `add_heading` 承载 | 与 T4.3 一致 |
| `indent` | 块层缩进承载（§2.1） | 不在 span 层重复 |
| `invisible` | 无承载 | KD-BR-03 |

### 2.3 锚定对象（8 类中 7 类持久化 + Link 排除）

| core 变体 | rich 承载 | 可逆字段 | 旁路/降级 |
| --- | --- | --- | --- |
| `CodeBox` | `CODE_BLOCK` 文本块（`add_code_block`）；`CodeBlockData.language` ← `syntax`（`""`/`plain-text`/`custom-colors` → `None`）；`InlineContent.plain(text)`；块对齐 ← `justification` | `text`、`syntax`、`justification`（块对齐）、`char_offset` | 宽高/单位/括号高亮/行号 KD-BR-04 |
| `TableHeavy` / `TableLight` | `Grid` 块（`BlockKind::table`）；`parse_table` 出网格 → `TableBlock`；heavy=0.75pt 边框+首行表头，light=0.5pt 浅边框（同 T4.3） | 单元格纯文本网格、heavy/light 变体、`char_offset` | 原始 XML 片段、`col_min/col_max`、格内富文本 KD-BR-05/08；对象 justification KD-BR-09 |
| `ImagePng` | 内联 `InlineObject::Image`：`asset_id` = `data:image/png;base64,<blob>`；对象载体 span 样式承载 `link`（`object_link_style`） | `png` 字节、`link`、`char_offset` | alt 文本、显示尺寸 KD-BR-06；对象 justification KD-BR-09；PNG 解码失败不产生对象（容错） |
| `ImageAnchor` | 内联 `SmartChip`（`ChipKind::Tag`）；标签编码 §3.1 | `anchor_name`、`state`、`char_offset` | 对象 justification KD-BR-09 |
| `ImageLatex` | `ct:latex` 文本块；`InlineContent.plain(latex)`；块对齐 ← `justification` | `latex` 全文（不截断）、`justification`、`char_offset` | 不编译公式、不渲染矢量 |
| `ImageEmbFile` | `ct:embfile` 文本块；编码 §3.2；块对齐 ← `justification` | `file_name`、`blob`、`time`、`justification`、`char_offset` | 不在此层打开文件/解析 MIME |
| `Link` | 不映射（transient） | — | 链接真值在 span `link` |

### 2.4 对象定位与顺序

- `char_offset` 保持 Unicode scalar 语义；前向组装时按块文本 scalar 长度把对象分到
  内联（PNG/Anchor）/块级（CodeBox/Table/Latex/EmbFile）/尾段三组，分组算法沿用 T4.3
  `partition_objects` 口径（对象偏移 ≥ 全文字长时落尾段）。
- 内联对象以 `\u{FFFC}` 哨兵占位，哨兵不贡献 core 可搜索文本。

## 3. 可逆旁路编码（gpui-rich 无原生表达的元数据）

桥接不新增三方依赖；`CustomPayload` 类型化旁路依赖 `serde` derive（ct-editor 当前未声明，
见 §8 OBS-01）。v1 采用 built-in 对象/块内的稳定字符串编码承载可逆字段，格式固定、可解析、
容错；后续 A0 批准引入 serde 后可升级为 `CustomPayload` 类型化旁路，core 契约不变。

### 3.1 Anchor chip 标签格式

```
ct:anchor|<state_token>|<anchor_name>
```

- `state_token`：`none` / `exp` / `col`（对应 `AnchorExpandedState::None/Expanded/Collapsed`）。
- `anchor_name`：原样保留（可能含空格、冒号）；`splitn(3, '|')` 解析。
- 反向解析失败（前缀不匹配、字段不足）→ 丢弃该 chip，不计入 anchors。

### 3.2 EmbFile 块文本编码

```
ct:embfile|<unix_time>|<file_name>
<base64 std, blob>
```

- 第一行头部 `splitn(3, '|')`；`time` 解析失败 → 该对象丢弃。
- 其余文本为 blob 的标准 base64（可跨多行，解码前先剥空白）；解码失败 → 丢弃该对象。
- 文件名可能含 `|`，按头部第三段整体保留。

### 3.3 自定义块 kind 常量

| kind 字符串 | 用途 |
| --- | --- |
| `ct:latex` | LaTeX 源码块 |
| `ct:embfile` | 嵌文件编码块 |

块 kind 字符串比较走 `Arc<str>` 等价（`kind.as_ref()`），不依赖 kind 注册/扩展表。

## 4. 反向映射（rich → core）

### 4.1 块遍历

| rich 块 | core 映射 |
| --- | --- |
| `paragraph` / `heading` 文本块 | 一个 `Block`：`justification` ← `BlockStyle.align`；标题层级落到该块全部 span 的 `scale`（`Hn`）；缩进 ← `indent_start_pt / INDENT_PT_PER_LEVEL` 取整 |
| `CODE_BLOCK` 文本块 | `AnchoredObject::CodeBox`（`text` ← `content.text`；`syntax` ← `CodeBlockData.language`，`None` → `""`；`justification` ← 块对齐） |
| `ct:latex` 文本块 | `AnchoredObject::ImageLatex` |
| `ct:embfile` 文本块 | `AnchoredObject::ImageEmbFile`（§3.2 解码） |
| `Grid` 块 | `AnchoredObject::TableHeavy/TableLight`；边框宽度 0.5pt → light，其余 → heavy；单元格文本取各 cell 首块纯文本 |
| `Container` / `Leaf` / 未知 kind | 跳过；`tracing::debug!` 记录，不进入 `blocks`/`anchors` |

### 4.2 内联 span 重建

遍历 `InlineContent.spans`，按 `range` 切 `content.text`：

| `InlineStyle` 字段 | `SpanStyle` 字段 | 口径 |
| --- | --- | --- |
| `weight = Some(BOLD)` | `weight = Some(Heavy)` | 其他数值权重 → `None` |
| `italic = Some(true)` | `italic = true` | `Some(false)`/`None` → `false` |
| `underline = Some(Solid)` | `underline = true` | 波浪线 → `false` |
| `strikethrough = Some(true)` | `strikethrough = true` | |
| `font_family == "monospace"` | `family = Some(Monospace)` | |
| `color` | `foreground = Some("#rrggbb")` | `r/g/b` 两位十六进制；alpha 丢弃 |
| `background` | `background = Some("#rrggbb")` | 同上 |
| `link.href` | `link = Some(href)` | 原样串，不再二次解析 |
| `baseline_shift = Superscript/Subscript` | `scale = Some(Sup/Sub)` | |
| `font_size_pt ≈ BASE_FONT_PT × SMALL_SCALE` | `scale = Some(Small)` | 近似判定，KD-BR-02；偏离容差内不判 Small |
| 块标题层级 | 该块 span `scale = Some(Hn)` | 与 span 自身 scale 冲突时以块标题为准 |

相邻同重建样式的 span 是否合并由实现自由（不影响 `plain_text()` 与偏移语义）。

### 4.3 内联对象重建

| rich 对象 | core 对象 | 口径 |
| --- | --- | --- |
| `Image { asset_id, .. }` | `ImagePng`：`png` ← data URI base64 解码；`link` ← 哨兵覆盖 span 的 `link.href`（无链接 → `""`） | data URI 前缀不符/解码失败 → 丢弃 |
| `SmartChip` 标签匹配 §3.1 | `ImageAnchor` | 解析失败丢弃 |
| `SmartChip` 其他标签 / `FootnoteRef` / 未知 `Custom` | 丢弃 | debug 记录 |

### 4.4 偏移重建

- 维护当前 scalar 游标；段落内联对象偏移 = 游标 + 对象 `byte_offset` 前缀文本的 scalar 数。
- 块级对象偏移 = 当前游标（块起点；KD-BR-07 允许块内中段偏移退化为块边界）。
- 反向产出的 `anchors` 按遍历顺序追加；不再重排序（调用方如需 `offset ASC` 归并由事务层处理）。

## 5. 可逆性口径与往返相等判据

### 5.1 必须往返相等（可逆项）

以下字段在 core → rich → core 后必须 `PartialEq` 相等（单测断言）：

1. 段落文本、span 文本与顺序；
2. 粗/斜/下划线/删除线/等宽/前景色/背景色（24 位）/链接串/上下标；
3. 标题层级、缩进层级、块对齐；
4. CodeBox：`text`、`syntax`（空串归一）、`justification`；
5. Table：heavy/light 变体、单元格纯文本网格；
6. ImagePng：`png` 字节、`link`；
7. ImageAnchor：`anchor_name`、`state`；
8. ImageLatex：`latex` 全文；
9. ImageEmbFile：`file_name`、`blob`、`time`；
10. 各类对象 `char_offset`（在 §4.4 口径下）、持久化对象 `kind`。

### 5.2 不可逆项（不伪造相等，KD 候选）

| 编号 | 损失项 | 说明 |
| --- | --- | --- |
| KD-BR-01 | 48 位/16 位色、alpha 通道 | rich 为 8-bit RGBA；反向输出 `#rrggbb`，原始高位/透明通道不可还原 |
| KD-BR-02 | `Small` 字号与显式字号 | Small 压成绝对 pt；反向按 pt 近似判定 Small，显式字号不可区分 |
| KD-BR-03 | `invisible` 标志 | gpui-rich 无对应字段，反向恒 `false` |
| KD-BR-04 | CodeBox 宽高/单位/括号高亮/行号 | 反向取 core 缺省值；T5.6 编辑层补齐前不承载 |
| KD-BR-05 | Table 原始 XML 片段、`col_min/col_max` | 反向由网格重建规范片段；列宽极值丢失 |
| KD-BR-06 | PNG alt 文本、显示尺寸 | core 模型本无尺寸字段；alt 不承载 |
| KD-BR-07 | 块级对象块内中段偏移 | 反向退化到块边界偏移 |
| KD-BR-08 | 表格格内富文本 | 单元格只保留纯文本 |
| KD-BR-09 | Table/ImagePng/ImageAnchor 的对象 justification | 仅 CodeBox/Latex/EmbFile 经块对齐保留；其余反向取 `Left` |
| KD-BR-10 | 非标准下划线/波浪线、其他字族 | 无枚举对应，反向丢弃 |

> 以上编号为 T5.1 候选 KD，正式登记到 `spec/known-diffs.md` 由 A0 合并流程处理；本任务
> 不修改 known-diffs。

## 6. 与 T4.3 管线的复用关系

- 复用：`parse_color`、`link_color`、`object_link_style`、`heading_level`、`block_style`、
  `parse_table`、`BaseStyle` 概念（节点基底不进桥）。
- 不复用：`builder.rs` 的 200 字符截断、图片解码失败占位 chip、Anchor 三态图标标签、
  EmbFile/LaTeX 文件名占位——桥接链路必须保留完整可逆数据。
- 不破坏 T4.3 现有单测与 5 个 fixtures 冒烟；本任务改动不删除/重命名 `render/**` 公开符号。

## 7. 容错策略

1. 任何解析失败（颜色串、base64、base64 图片、chip 标签、EmbFile 头/体、表格片段）丢弃
   对应元素，继续处理后续元素；不中断整块/整节点。
2. 未知块 kind、未知内联对象变体、缺失 span 区间 → 跳过并 `tracing::debug!`。
3. 空 `NodeContent` → 含一个空段落的 `Document`；空 rich 文档 → 空 `NodeContent`。
4. 生产路径不使用 `panic!`/`unwrap`/`expect`/`unreachable!`；单测内除外。
5. 不启 GUI、不 spawn 进程、不读文件系统（fixtures 只出现在集成测试）。

## 8. 未决项（OBS，提交给 A0/C 审查）

- **OBS-01（依赖口径）**：`CustomPayload` 类型化旁路需要 `serde`（derive）与可选
  `serde_json`；当前 ct-editor 未声明，本任务按 §3 字符串编码旁路交付。若 A0 要求类型化
 旁路，需批准将 workspace 基线内已固定的 `serde = 1.0.230` / `serde_json = 1.0.157` 移入
  ct-editor 依赖。
- **OBS-02**：反向 Table 规范 XML 片段的生成格式（表头列宽/实体转义顺序）在 T5.7 表格
  编辑落地前不固化；v1 反向 `text` 字段填重建片段，比较口径排除该字段（§5.2 KD-BR-05）。
- **OBS-03**：节点基底样式（NodeData flags）与桥接内容的合并点，待 T5.2 事务层定型后回填。
- **OBS-04**：`font_size_pt` 判 Small 的容差常量在单测内固定；若上游出现显式 9.13pt 文本，
  会被近似为 Small（KD-BR-02）。

## 9. 测试口径

### 9.1 单元测试（`crates/ct-editor` 内）

- 全样式 span 往返：粗/斜/下划线/删除线/等宽/前景/背景/链接/上下标/标题/缩进/对齐 逐项。
- 7 类持久化锚定对象往返：§5.1 可逆字段断言相等。
- 容错：损坏 PNG、非法颜色串、畸形 chip 标签、畸形 EmbFile 头/体、未知块 kind、空块/空节点。
- 链接四类（webs/node/file/fold/Unknown）串往返。

### 9.2 集成测试（`crates/ct-editor/tests/bridge_roundtrip.rs`）

- fixtures：`test_документ.ctb`、`test_документ.ctd`、`MULTI_NODE_TEST_FIXTURE.ctd`、
  `test_pdf_unicode_link.ctd`、`test_папка`（multifile）逐节点：
  1. 读 core `NodeContent` → `core_to_rich` → `rich_to_core`；
  2. `plain_text()` 与原节点一致；
  3. 持久化 anchors 种类计数与可逆字段抽查（按 §5.1 口径，排除 §5.2 不可逆项）。
- 不截图、不启 GUI。

### 9.3 验收命令（各一次，离线）

```
cargo test -p ct-editor --offline --locked
cargo fmt --check -p ct-editor
cargo clippy -p ct-editor --all-targets --offline --locked -- -D warnings
```

不跑 workspace 全量与 `scripts/check.sh`（A0 合并前统一执行）。

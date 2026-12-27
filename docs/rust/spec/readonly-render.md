# 只读渲染规格（T4.3，v1.0 A 阶段定稿）

> 状态：**spec v1.0（A 阶段）**，供 B 实现 / C 独立审查。写域：`docs/rust/spec/readonly-render.md`、`docs/rust/plan/tasks/T4.3.md`、`docs/rust/plan/handoff/T4.3-A.md`；B 阶段实现落点 `crates/ct-editor/src/render/**`（及 `crates/ct-ui` 内的接线薄层，见 §7）。
> 上游基线：`giuspen/cherrytree` `master @ 1d4923ea`（v1.7.4，2026-12-24）；gpui 栈基线：`gpui-kit 0.10.0`（传递 `gpui-pre 0.3.12`）+ `gpui-rich 0.1.0-pre.3`（`default-features = false, features = ["gpui"]`），见 `docs/rust/spikes/gpui-linux.md` 与 `docs/rust/spikes/gpui-rich-render.md`。
> 本规格只覆盖 **M4 只读浏览**：节点内容的只读渲染、样式映射、锚定对象呈现与只读交互策略。编辑、事务、IME、剪贴板写入、表格/代码框/图片编辑均归 M5（T5.x），不在本任务实现范围。

## 0. 范围、证据等级与复现命令

### 0.1 证据等级

| 标记 | 含义 |
| --- | --- |
| [H] | 计划/既有规格：`REIMPLEMENTATION_PLAN.md` §3/§7/§10.5/附录 A、`core-model.md`、`richtext-markup.md`、`gpui-linux.md` |
| [S] | 上游源码：`out/oracle-src/src/ct/ct_text_view.cc`、`ct_codebox.cc`、`ct_table.cc`、`ct_table_light.cc`、`ct_table.h`、`ct_image.cc`、`ct_actions_others.cc`、`ct_const.h`、`ct_config.h/cc`、`ct_storage_xml.cc` |
| [R] | 由规格/API 推理得到，尚无运行期证据，B 阶段在 Xvfb 冒烟中复核 |
| [T] | fixtures 实测：`crates/ct-testkit/fixtures/test_документ.ctb/.ctd`、`MULTI_NODE_TEST_FIXTURE.ctd` 等 |

### 0.2 取证命令（仓库根目录）

```bash
# gpui-rich 0.1.0-pre.3 公开 API（本地 registry，只读）
ls /home/user/.cargo/registry/src/index.crates.io-*/gpui-rich-0.1.0-pre.3/src/
# 上游只读渲染相关源码
git show upstream/master:src/ct/ct_text_view.cc | sed -n '234,285p;337,390p;492,530p;786,873p'
git show upstream/master:src/ct/ct_codebox.cc | sed -n '134,203p;293,315p;397,400p'
git show upstream/master:src/ct/ct_table.h | sed -n '31,136p;207,266p'
git show upstream/master:src/ct/ct_image.cc | sed -n '102,235p;240,315p;411,600p'
git show upstream/master:src/ct/ct_actions_others.cc | sed -n '405,470p'
git show upstream/master:src/ct/ct_storage_xml.cc | sed -n '610,665p'
git show upstream/master:src/ct/ct_const.h | sed -n '98,180p;189,192p;238,257p'
# fixtures 表格/代码框/图片片段
python3 - <<'PY'
import re
s=open('crates/ct-testkit/fixtures/test_документ.ctd',encoding='utf-8').read()
for tag in ('codebox','table','encoded_png'):
    for m in re.finditer(r'<'+tag+r'[^>]*?(/>|>.*?</'+tag+r'>)', s, re.S):
        print(m.group(0)[:300]); print('-----')
PY
```

### 0.3 与既有契约的边界

- 数据模型真值以 `core-model.md` v1.0 冻结为准：`Document/NodeEntry/NodeContent/Block/TextSpan/SpanStyle/AnchoredObject` 及 8 类锚定对象。本任务**不改 `ct-core`**；`SpanStyle` 字段含义、`char_offset`（Unicode scalar 计数）、链接双重身份（真值在 `SpanStyle::link`）均沿用 core 契约。
- 富文本标记解析（storage markup → IR）归 `ct-format`（T1.4，`richtext-markup.md`）；本任务只消费已规范化的 `NodeContent`，不重复解析 markup。
- 依赖硬规则（计划 §3）：`gpui*` 类型只出现在 `ct-editor`/`ct-ui`；gpui-rich 类型不得越过 `ct-editor` 边界回渗到 `ct-core`；`ct-core` 不依赖任何 GUI crate。
- 写域隔离（计划 §7.5）：本任务只写 `crates/ct-editor/**`（`render/**`）与本规格/任务卡/handoff；`crates/ct-ui/**` 仅在 §7. 规定的接线薄层内修改；不改 `ct-core`/`ct-format`/`ct-storage`/`ct-testkit`/fixtures/`scripts/**`/`status.json`/`known-diffs.md`。

## 1. 总体渲染管线

### 1.1 分层与数据流

```text
ct-core Document (tree + NodeContent，纯内存模型)
        │  只读引用；不做反向修改
        ▼
ct-editor render model（纯 Rust，无 gpui 类型）
  RenderNode { node_id, name, node_style: NodeStyleBase, blocks: Vec<RenderBlock>,
               anchors: Vec<RenderObject> }
        │  §2 映射：纯函数转换，可单测
        ▼
gpui-rich model::Document（BlockNode 树 + InlineContent/InlineStyle/TableBlock/Leaf）
        │  §3/§4 组装
        ▼
gpui-rich RichDocumentView（InteractionPolicy::viewer() 只读策略）
        │  事件：LinkActivated / SelectionChanged / HoverChanged / ContextMenuRequested / ViewportChanged
        ▼
ct-ui 接线层：节点切换、链接分发、主题/配置、树选中联动（T4.1/T4.2/T4.4 协作边界）
```

- **两层转换**：core → render model（纯函数，可脱离 GPUI 单测）；render model → gpui-rich `Document`（含 BlockId/布局对象组装）。gpui-rich 类型不出现在第一层，满足计划 §3 规则 3。
- **节点粒度**：一个节点对应一份 gpui-rich `Document`；切换节点时重建该节点的 `Document` 并通过 `RichDocumentView::replace_document` 替换（§7.2），不为每个节点常驻一个 view。
- **只读不变量**：本任务路径上不构造任何 `Transaction`/编辑命令；`Document` 组装完成后视为快照。

### 1.2 模块落点（B 阶段实际）

```text
crates/ct-editor/src/
  lib.rs            // 重导出；#![forbid(unsafe_code)]
  render/
    mod.rs          // 子模块导出
    model.rs        // RenderNode/RenderBlock/RenderObject 纯结构（无 gpui 类型）
    style_map.rs    // 基底 + span → InlineStyle/BlockStyle；颜色解析（纯函数）
    table_grid.rs   // Table.text → 纯文本网格（行列/列宽/容错）（纯函数）
    builder.rs      // render model → gpui-rich Document（代码框/表格/图片/锚点/占位组装）
    pane.rs         // ReadonlyPane：封装 RichDocumentView、viewer 策略、事件回调
  tests/
    render_fixtures.rs  // 逐节点构建快照的集成冒烟（ct-storage dev-dep）
```

模块文件清单为建议；B 阶段将原建议的 `codebox.rs`/`object.rs` 并入 `builder.rs`。纯函数映射层（`style_map.rs`/`table_grid.rs`/颜色解析）与 GPUI 视图层（`pane.rs`）分离，可在无显示环境下单测。

### 1.3 与上游渲染管线的对应关系

| 上游（GTK/SourceView） | 本任务（gpui-rich） | 证据 |
| --- | --- | --- |
| `Gtk::TextView` + `Gtk::TextBuffer` 富文本槽/标签 | `RichDocumentView` + `model::Document` 的 `Text` 块 + `InlineContent` 样式跑 | [S] `ct_text_view.cc`；[H] `gpui-linux.md` §3 |
| `GtkSourceView` 代码框语法高亮 | v1 纯等宽文本块；语法高亮延迟到 T5.6（§4.2、§9.1） | [S] `ct_codebox.cc:134-151` |
| `CtTableHeavy`（`Gtk::Grid` + 每格 `CtTextView`） | gpui-rich `Grid` 块 `TableBlock`，边框较重 | [S] `ct_table.h:207-266` |
| `CtTableLight`（`Gtk::TreeView` + `ListStore` + `Entry`） | 同一 `TableBlock`，边框更浅、无表头强调 | [S] `ct_table.h:136-205`、`ct_table_light.cc` |
| `CtImagePng/Anchor/Latex/EmbFile` 锚定控件 | inline `InlineObject::Image` / Leaf 占位块（§4.4） | [S] `ct_image.cc` |
| 链接标签 `link_<type>_<target>` + 点击分发 | `InlineStyle.link` + `RichDocumentEvent::LinkActivated`，host 分发 | [S] `ct_text_view.cc:514-520`、`ct_actions_others.cc:405-470` |

## 2. 视图模型（core → render model）

### 2.1 `RenderNode` 字段

| 字段 | 来源（core） | 说明 |
| --- | --- | --- |
| `node_id: NodeId` | `Document` 节点映射键（`Document::node(id)`） | 供树选中/锚点回链 |
| `name: String` | `NodeData.name` | 节点名；标题栏/页眉由 T4.1/T4.4 呈现，本任务内容区不重复渲染 |
| `node_style: NodeStyleBase` | `NodeData` 节点级默认样式 | §3.1，作为节点内所有 span 的基底样式 |
| `blocks: Vec<RenderBlock>` | `NodeContent.blocks` | 段落有序序列 |
| `anchors: Vec<RenderObject>` | `NodeContent.anchors` | 按 `char_offset` 非降序；同 offset 保持稳定次序 |

`RenderBlock { justification: Option<Justification>, spans: Vec<RenderSpan> }`；`RenderSpan { text: String, style: SpanStyle }`（直接复用 core 类型，不另起字段）。

- **共享节点**：`NodeEntry.shared_master_id = Some(master)` 时，渲染前先解析到 master 条目，按 master 的 `data/content` 呈现（core-model 共享节点语义）；v1 读取侧解析，不复制、不回填 master 内容。

`RenderObject` 是 core `AnchoredObject` 的只读投影，保留全部渲染决策所需字段（offset/justification/载荷），不引入 GPUI 类型：

| core 变体 | 渲染去向 | § |
| --- | --- | --- |
| `CodeBox` | 块级代码块 `Text` 块（`CodeBlockData`） | §4.2 |
| `TableHeavy` / `TableLight` | 块级 `Grid` 块 `TableBlock` | §4.3 |
| `ImagePng` | inline `InlineObject::Image`（失败退占位） | §4.4.1 |
| `ImageAnchor` | inline/leaf 锚点图标占位 | §4.4.2 |
| `ImageLatex` | leaf 占位块（不编译公式） | §4.4.3 |
| `ImageEmbFile` | leaf 文件占位块（chip + 文件名） | §4.4.4 |
| `Link`（transient） | 不作为独立对象；链接真值在 span `link` 属性 | §4.5 |

### 2.2 节点级基底样式（`NodeStyleBase`）

上游节点级样式（`NodeData` 的 `is_bold/is_italic/is_underline/is_strikethrough/foreground_rgb24`）作用于整个节点富文本，span 属性在其上覆盖。映射：

| `NodeData` 字段 | 基底 `InlineStyle` 项 |
| --- | --- |
| `is_bold` | `weight = Some(FontWeight::BOLD)`（false → `None`，继承默认） |
| `is_italic` | `italic = Some(true)` |
| `is_underline` | `underline = Some(UnderlineKind::Solid)` |
| `is_strikethrough` | `strikethrough = Some(true)` |
| `foreground_rgb24` | `color = Some(RgbaColor::rgb(...))` |

- 纯文本节点（`syntax != "custom-colors"`）：基底样式不叠加节点级富文本标志（上游 plain-text 节点走裸文本路径）。
- 基底与 span 样式合并语义：gpui-rich `InlineStyle::merge` 以 `Some` 覆盖 `None`；本任务在 `style_map.rs` 中先合成基底再逐 span 覆盖。

### 2.3 顺序与 offset 注入

- `blocks` 保持阅读顺序；`anchors` 按 `char_offset` 非降序（core 不变量）。
- 组装 gpui-rich `Document` 时，按文本流位置交错输出段落块与块级对象；inline 对象（图片/锚点）在其所属段落内以 `OBJECT_REPLACEMENT_CHAR ('\u{FFFC}')` 哨兵占位（gpui-rich `InlineObject` 约定）。
- `char_offset` 为 Unicode scalar 计数；gpui-rich 地址为 UTF-8 字节偏移。scalar → byte 转换在 builder 内完成（core-model §8 已规定），**不得改动 core 偏移语义**；空节点/越界 offset 按 §8.3 容错。

## 3. 段落与字符样式映射

### 3.1 `SpanStyle` → `InlineStyle` 映射表

| core `SpanStyle` 字段 | gpui-rich `InlineStyle` 字段 | 映射规则 | 不支持/降级 |
| --- | --- | --- | --- |
| `weight: Some(Weight::Heavy)` | `weight: Some(FontWeight::BOLD)` | 粗体；`None` → `None` 继承 | — |
| `italic: true` | `italic: Some(true)` | — | — |
| `underline: true` | `underline: Some(UnderlineKind::Solid)` | 仅 single；上游 double 不被 IR 承载（KD-05） | double 样式无映射 |
| `strikethrough: true` | `strikethrough: Some(true)` | — | — |
| `scale: Some(TextScale::H1..H6)` | 块级 `BlockStyle.named_style = Some(StyleId::heading(n))` + 段内字号/粗体 | 标题层级落到命名样式；字号取 `StyleId::heading(n)` 内置值（§3.3） | 上游 Pango 标题字号为配置值，v1 以 gpui-rich 内置标题样式为准（KD-RO-10） |
| `scale: Some(TextScale::Small)` | `font_size_pt` 缩小（建议 0.83× 基准字号，[R] 可调） | 小号文本 | — |
| `scale: Some(TextScale::Sup)` | `baseline_shift: Some(BaselineShift::Superscript)` | 上标（gpui-rich 自动缩 0.68× 并上移） | — |
| `scale: Some(TextScale::Sub)` | `baseline_shift: Some(BaselineShift::Subscript)` | 下标 | — |
| `indent: Some(n)` | `BlockStyle.indent_start_pt = n × INDENT_PT_PER_LEVEL` | 缩进层级；`INDENT_PT_PER_LEVEL` 建议 12.0 pt（[R] 可调，§3.4） | 上游 `INDENT_MARGIN = 50` 设备 px（`ct_const.h:192`），pt/px 口径差异登记 KD-RO-09 |
| `family: Some(FontFamily::Monospace)` | `font_family: Some(Arc::from("monospace"))` | 等宽 | — |
| `foreground: Some(raw)` | `color: Some(RgbaColor)` | 颜色串解析 §3.2；解析失败 → `None` 继承 | 非法色串不报错、不 panic |
| `background: Some(raw)` | `background: Some(RgbaColor)` | 同上 | 非法色串 → `None` |
| `invisible: true` | 无直接对应 | v1 决策见 §9.2（KD-RO-04） | gpui-rich 无 invisible 标志位 |
| `link: Some(raw)` | `link: Some(LinkTarget { href, title: None })` | 经 `ct_format::LinkTarget::parse` 解析；`href` 用 `to_raw()` 规范化串（§4.5） | 解析失败 `Unknown(raw)` 仍保留为 href，可点击但分发按未知处理 |

### 3.2 颜色串解析（纯函数，必须单测）

- 接受格式：`#rrggbb`（24 位）、`#rrrrggggbbbb`（48 位，每通道取高 8 位，对齐 core-model §3.2 /上游 `CtRgbUtil`）；`#rrggbbaa`/`#rrrrggggbbbbaaaa` 可解析时取 alpha，否则 alpha=255。
- 解析失败（空串、非 `#` 前缀、长度/十六进制非法）→ `None`，不 panic；不 trim 之外的修复。
- 输出 `RgbaColor { r, g, b, a }`；颜色归一化不在 core 层做（core 保留原始串）。

### 3.3 标题/段落块样式（`BlockStyle`）

| core 来源 | gpui-rich `BlockStyle` | 规则 |
| --- | --- | --- |
| `Block.justification: Some(Left/Center/Right/Fill)` | `align: TextAlign::Left/Center/Right/Justify` | `None` → `Left`（上游默认） |
| 标题 span `scale=h1..h6` | `named_style = StyleId::heading(n)`；`space_before/after` 取命名样式内置值 | 同一块内多个标题 span 时以最高层级为准（[R]） |
| 普通段落 | `named_style = Some(StyleId::NORMAL)` | — |
| 代码框/表格/图片对象 | 见 §4，不走段落 `BlockStyle` | — |

### 3.4 缩进与字号口径

- 缩进层级 `n` 与上游边距语义对齐（上游 `INDENT_MARGIN * indentVal`，`ct_main_win_buffer` 缩进动作）；v1 以 pt 近似，常量集中在 `style_map.rs`，B 阶段在 Xvfb 走查中与上游截图比对后微调。
- 基准字号默认取 gpui-rich 主题（11.0 pt）；节点级/代码框字号由 T4.1 配置加载后通过主题/样式覆盖传入，本任务不直接读配置文件。

## 4. 块级对象映射

### 4.1 总览

| 对象 | gpui-rich 形态 | 关键载荷 | 交互（v1） |
| --- | --- | --- | --- |
| CodeBox | `Text` 块 + `CodeBlockData { language }`，等宽字体 + 代码框背景/边框 | text/syntax/行号/折行/宽高 | 只读；复制走 viewer `code_copy` 策略 |
| TableHeavy | `Grid` 块 `TableBlock`，默认边框 | 行列纯文本、列宽 | 只读；无单元格编辑/Tab 导航 |
| TableLight | 同上，浅边框、无表头强调 | 同上 | 只读 |
| ImagePng | inline `InlineObject::Image` | PNG bytes → data URI；尺寸 | 点击跟随自身 link（若有） |
| ImageAnchor | inline/leaf 锚点图标 | anchor_name、展开态 | v1 静态图标；折叠/展开交互延迟 T4.4 |
| ImageLatex | leaf 占位块 | LaTeX 源码文本 | 不编译；显示占位 + 源码标签 |
| ImageEmbFile | leaf 占位块（chip） | file_name、blob、time | 显示文件名；打开动作延迟 T4.4 |
| 链接 span | `InlineStyle.link` | `LinkTarget` | 点击发 `LinkActivated`，host 分发 |

### 4.2 代码框（CodeBox）

**上游行为** [S]：`ct_codebox.cc` 基于 `GtkSourceView`；语言由 `syntax` 决定，`TABLE_CELL_TEXT_ID/RICH_TEXT_ID/PLAIN_TEXT_ID` 关闭高亮；`show_line_numbers` 控制行号槽；`highlight_brackets` 控制括号匹配高亮；折行受 `lineWrapping`/`codeboxAutoResizeW` 配置控制；宽高 `width/height` 与 `width_in_pixels` 控制框架尺寸；`justification` 水平对齐。

**v1 映射**：

| `CodeBox` 字段 | gpui-rich 处理 |
| --- | --- |
| `text` | 按 `\n` 分段进入代码块 `InlineContent`；保留原始空白/缩进/Unicode |
| `syntax` | `CodeBlockData.language = Some(syntax)`；空串/`plain-text`/`custom-colors`/表格单元格标识 → `None` |
| `show_line_numbers` | v1 **未映射**到行号槽开关（字段保留在 render model）；行号呈现随 T5.6 代码框能力一并接入（KD-RO-11） |
| `highlight_brackets` | v1 不实现括号匹配高亮（纯展示）；字段保留，登记 §9.2 |
| `width/height/width_in_pixels` | v1 按内容自适应；固定宽高约束延迟 T5.6；`justification` 映射到块对齐 |
| 折行 | v1 跟随 gpui-rich 代码块默认折行；不做上游 `codeboxAutoResize*` 配置映射 |

**语法高亮决策**：T4.3 **不引入 syntect/two-face**；代码框以等宽纯文本呈现。语言名仅作为标签展示（gpui-rich 代码块语言标签位）。语法高亮在 T5.6（代码框编辑）一并评估接入；若 M4 走查要求配色区分，按 §9.1 记录降级结论。

### 4.3 表格（TableHeavy / TableLight）

**上游行为** [S]：
- 表格 XML 片段（`Table.text`）：`<table char_offset justification col_min col_max col_widths [is_light="1"]><row><cell>纯文本</cell>…</row>…</table>`；单元格为单个文本节点，**不持久化单元格内富文本**（`ct_storage_xml.cc:625-645`：light 格存 `Glib::ustring`，heavy 格存 `CtTextCell{textContent, TABLE_CELL_TEXT_ID}`）。
- `CtTableHeavy`：`Gtk::Grid` 布局，每格一个文本视图，边框/表头强调较重；`CtTableLight`：`TreeView`+`ListStore`，轻量边框。

**v1 映射**：

1. `table_grid.rs` 纯函数解析 `Table.text`：
   - 提取 `col_widths`（逗号分隔整数 pt）；缺省列宽由 `col_min/col_max` 兜底；列数取最大行列数。
   - 逐 `<row>` 收集 `<cell>` 文本；缺格补空串；行列不齐不报错（宽容降级）。
   - 解析失败（无 `row`/`cell`、XML 截断）→ 退化为单格占位（§8.3），不 panic。
2. 组装 `TableBlock` 并经 `BlockNode::table(TableBlock)`（`kind = block_kinds::TABLE` 内置表）+ `Document::push_block` 入文档（`model/block.rs:715-719,1149`；无独立 `add_table` 便捷方法）：
   - `columns: Vec<ColumnSpec>`：有列宽 → `ColumnSpec::FixedPt(w)`；否则 `ColumnSpec::Auto`。
   - `rows: Vec<TableRow>`：每行 `TableCell { blocks: [段落块(纯文本单元格)], ... }`；单元格内文本按纯段落呈现（与上游不持久化格内样式一致）。
   - **Heavy**：`border_style = TableBorderStyle { width_pt: 0.75, color: 默认边框色 }`；首行可按表头强调（`TableRow.is_header = true`）。
   - **Light**：更浅边框（建议 `width_pt: 0.5`，色值降饱和，[R] 走查微调）；`is_header = false`。
3. `justification` 映射表格块对齐；`col_min/col_max` 作为列宽自适应区间参考，不写入 gpui-rich 列规格。

**不实现**：单元格编辑、Tab/Shift-Tab 导航、行列增删、列宽拖拽、单元格背景/合并单元格（上游 fixture 未出现 colspan/rowspan；gpui-rich `TableCell.colspan/rowspan` 预留，v1 置 1）。

### 4.4 图片类对象

#### 4.4.1 ImagePng

- 载荷：`png: Vec<u8>`、`link: String`、`justification`。
- 组装：`base64` 编码为 `data:image/png;base64,<...>` URI → `ImageAssetId::new(uri)`；`InlineObject::Image { asset_id, alt: 文件名/空, width_pt, height_pt, valign: Middle }`。
- 尺寸：经 `png`  crate 读取 IHDR 取得原生宽高（px 近似 pt，[R]）；解码失败/尺寸缺失 → 固定占位尺寸（建议 96×64 pt）占位块。
- 点击：`link` 非空时按 §4.5 链接分发；空 link 不可点击。
- 降级：PNG 字节损坏/空 blob → 图片占位（边框 + 破损图标标签），不 panic、不中断整节点渲染。

#### 4.4.2 ImageAnchor（标题锚点/折叠箭头）

- 载荷：`anchor_name`、`state: AnchorExpandedState`。
- v1 渲染静态图标占位（leaf 块或 inline chip），图标语义对齐上游 stock 标识 [S] `ct_image.cc:258-262`：

| `AnchorExpandedState` | 上游 stock id | v1 占位 |
| --- | --- | --- |
| `None` | `ct_anchor` | 锚点图标（⚣ / 占位符号） |
| `Expanded` | `ct_arrow-down` | 展开箭头 |
| `Collapsed` | `ct_arrow-left` | 折叠箭头 |

- 点击折叠/展开子树、锚点名跳转：v1 不实现（延迟 T4.4 / T5.x）；`anchor_name` 保留供后续定位。

#### 4.4.3 ImageLatex

- 载荷：`latex: String`（LaTeX 源码）。
- v1 **不调用任何 LaTeX 编译器**（不引入 `equation`/`mermaid` feature、不 spawn 子进程）；渲染 leaf 占位块：标签 `LaTeX` + 源码摘要（截断长度上限 §8.3），tooltip/alt 保留完整源码。
- 上游 `__ct_special.tex` 判定与危险命令过滤（`ct_image.cc:530-565`）属安全边界；v1 不渲染公式即不暴露该攻击面。

#### 4.4.4 ImageEmbFile（嵌入文件）

- 载荷：`file_name`、`blob: Vec<u8>`、`time: i64`。
- v1 渲染文件 chip：文件类型图标占位 + `file_name`（长文件名截断 + ellipsis）；`time` 不展示。
- 打开文件/另存：v1 不实现（延迟 T4.4 动作层）；blob 不在渲染层解码。

### 4.5 链接（span `link` 属性）

**上游行为** [S]：`ct_text_view.cc:514-520` 命中 `link_` 前缀标签 → `CtActions::link_clicked`（`ct_actions_others.cc:405-470`）按类型分发：`Webs` 浏览器打开（可配自定义动作）；`File` 校验 regular 文件后打开；`Fold` 打开目录（中键取父目录）；`Node` 跳转文档内节点（可带 anchor）。

**v1 映射**：

1. `SpanStyle.link` 原始串经 `ct_format::LinkTarget::parse` 结构化（`Webs/Node/File/Fold/Unknown`，规则见 `richtext-markup.md` §7）。
2. 写入 `InlineStyle.link = Some(LinkTarget { href: target.to_raw(), title: None })`；链接颜色按类型覆盖（§6.2），下划线由 gpui-rich 链接默认行为给出。
3. 点击事件：`RichDocumentEvent::LinkActivated { href }` → ct-editor pane 回调把 `href` 交回 `LinkTarget::parse` 还原类型，再上报 host 回调 `OnLinkActivated(LinkTarget)`。
4. **host 分发归属**：`Webs` 外部打开、`File/Fold` 校验与打开、`Node` 树内跳转均由 ct-ui/动作层完成（T4.4 接线）；T4.3 只保证链接可辨识、可点击、事件可达。`Unknown` 目标不触发任何外部动作。
5. 图片自身 `link`（ImagePng）复用同一分发通道。

## 5. 只读策略

### 5.1 策略选型

使用 gpui-rich 内置 `InteractionPolicy::viewer()`（`command.rs`：reading 全开、`editing.enabled = false`）：

| 能力 | viewer() 取值 | v1 口径 |
| --- | --- | --- |
| 文本选择 `reading.selection` | true | 允许拖选（与上游只读节点可复制一致） |
| 链接打开 `reading.links` | true | 链接可点击 |
| 标题折叠 `reading.heading_collapse` | true | gpui-rich 内置标题折叠保留；本任务不注入折叠状态 |
| 选择复制 `reading.selection_copy` | true | 允许复制纯文本/富文本片段（只读导出） |
| 代码复制 `reading.code_copy` | true | 代码框复制按钮可用 |
| 智能 chip `reading.smart_chips` | true | 不注册 chip 扩展，无实际影响 |
| `read_only_caret` | false | **不显示光标**：只读视图不出现插入 caret |
| 编辑 `editing.enabled` | false | 输入/粘贴/格式化/结构编辑/表格编辑/图片缩放/锚点编辑全部被策略门禁用 |
| 粘贴 `plain_paste/rich_paste` | （父级 enabled=false 遮蔽） | 不接受粘贴 |
| 历史 `editing.history` | true（被父级遮蔽） | 本任务不产生事务 |

- 补充约束：`RichEditor::focus_ring(false)` 关闭焦点环；不注册输入规则/补全菜单/拖拽放置；`FilesDropped` 事件不接文件落盘。
- 策略是用户交互门，不是安全边界（gpui-rich 文档：`CommandSource::Programmatic` 绕过策略）；本任务不存在编程路径的编辑入口。

### 5.2 上游只读节点语义对照

- 上游节点 `is_readonly` 时，buffer 设为不可编辑，编辑类动作先经 `_is_curr_node_not_read_only_or_error()` 拦截（`ct_text_view.cc:302,526,552`）；链接/选择/滚动仍可用。
- v1 策略与上游口径一致：**可看、可选、可复制、可点链接；不可输入/粘贴/改格式/改结构**。`NodeData.is_readonly` 的节点级标记在 M4 只作展示（只读角标归 T4.4）；视图策略对所有 M4 节点统一为 viewer。

### 5.3 命令禁用清单（v1 不接线）

输入、IME、撤销/重做、格式切换（粗斜/颜色/字号/链接编辑）、列表/缩进动作、表格结构命令、代码框编辑、图片拖拽缩放、节点内对象插入/删除、查找替换编辑、上下文菜单编辑项、拖拽放置写入。对应命令即使被键位触达，也被 `editing.enabled=false` 拒绝；不在 pane 注册任何编辑 action。

## 6. 字体、主题与颜色口径

### 6.1 主题

- `ViewConfig::with_theme(ThemeSource::FollowApp)`，跟随应用主题（T4.1 加载 `styles/*.xml` 后同步到 GPUI 主题；本任务不直接解析样式 XML）。
- 主题 token 取 gpui-rich `RichTheme`：`canvas.surface_background`、`canvas.text`、`blocks.code_background/code_border`、`blocks.table_header_background/table_cell_background/table_border`、`blocks.image_placeholder_*` 等（`gpui/theme.rs`）。
- 未覆盖的上游配色（§6.2）通过 `InlineStyle`/`BlockStyle` 显式传入，不依赖主题默认值。

### 6.2 链接与固定配色（上游 48 位常量 → 24 位）

`ct_const.h:98-101` [S]：

| 链接类型 | 上游 48 位色 | v1 24 位 `RgbaColor` |
| --- | --- | --- |
| Webs | `#00008989ffff` | `rgb(0x00, 0x89, 0xff)` |
| Node | `#071c838e071c` | `rgb(0x07, 0x83, 0x1c)` |
| File | `#8b8b69691414` | `rgb(0x8b, 0x69, 0x14)` |
| Fold | `#7f7f7f7f7f7f7f` | `rgb(0x7f, 0x7f, 0x7f)` |

- `Unknown` 链接沿用 gpui-rich 默认链接色 `RgbaColor::LINK`。
- 上游其他固定色：`DEFAULT_MONOSPACE_FG/BG`（`ct_const.h:123-124`）、行号色 `#777777`（`ct_const.h:132`）作为代码框/行号降级参考；v1 优先取主题 token，缺失时回退上述常量。

### 6.3 字体

- 正文/等宽/代码字体名由 T4.1 配置层提供（上游 `rtFont/codeFont/monospaceFont`，`ct_config.h:213-224`）；v1 builder 接收字体名覆盖，缺省回退 gpui-rich 主题字体与 `"monospace"`。
- CJK 字体回退依赖系统 fontconfig（`gpui-linux.md` §2.2：WQY Zen Hei / Noto Sans CJK）；CI/新环境需预装 CJK 字体，否则中文显示豆腐块（R6 跟踪项）。

## 7. 节点切换、滚动、锚点定位与 T4.1/T4.2 接口对接

> [O] B 阶段复核：T4.1 外壳已合入 `reimpl`（`ui-shell.md` + `crates/ct-ui/src/app.rs`），其内容区仍是占位槽（`app.rs` "Editor (T4.3 slot)"），`ShellApp`/`ShellState` 尚未持有 `Document`。本轮 ct-editor 落地了 `ReadonlyPane`，但**未在 ct-ui 接线**（避免与 T4.2 树侧栏冲突）；外壳接入、Document 持有与链接/节点跳转动作分发随 T4.4 完成。T4.2 树选中事件签名尚未落地，仍为假设。

### 7.1 实际落地的 ct-editor 接口（`render/pane.rs`）

```rust
// ct-editor（W2 界面层 crate，可使用 gpui 类型）
pub struct ReadonlyPane { view: Entity<RichDocumentView>, _link_subscription: Option<Subscription> }

impl ReadonlyPane {
    /// 用指定节点内容构建只读视图；节点不存在返回 `None`。
    pub fn new(document: &Document, node_id: NodeId, cx: &mut Context<Self>) -> Option<Self>;
    /// 切换节点：重建 gpui Document 并 `replace_document`；节点不存在返回 `false`，保留旧快照。
    pub fn show_node(&mut self, document: &Document, node_id: NodeId, cx: &mut Context<Self>) -> bool;
    /// 链接激活回调；href 在 pane 内重新解析为 `ct_format::LinkTarget` 后上交 host。
    pub fn on_link_activated<F>(&mut self, cx: &mut Context<Self>, handler: F)
        where F: FnMut(LinkTarget, &mut Context<Self>) + 'static;
    /// 底层视图句柄，供 ct-ui 装配 `RichEditor` 框架。
    pub fn view(&self) -> &Entity<RichDocumentView>;
}
```

- 构造：`ViewConfig::default()` + `with_policy(InteractionPolicy::viewer())` + `with_theme(ThemeSource::FollowApp)`，`open_external_links = false`。
- 主题/配置变化时，pane 可经 `RichDocumentView::configure(ViewConfigPatch)` 重配，不重建视图（T4.4 接线时使用）。
- 与 T4.1 的对接点：`ShellApp` 在内容槽持有 `Entity<ReadonlyPane>`，Document 引用由 T4.2/动作层提供；`ReadonlyPane::view()` 交给 `RichEditor::new` + `focus_ring(false)` 框架。

### 7.2 节点切换与滚动

- `show_node`：builder 重建 `model::Document` → `RichDocumentView::replace_document`；滚动位置回到顶部；清除旧选择/悬停态。
- 节点内容为空（`blocks` 空且无 anchors）→ 渲染占位提示（`with_placeholder` 或空段落），不 panic。
- 滚动 API：v1 不封装额外滚动方法；需要定位时由 gpui-rich 视图查询（`ViewportChanged` 事件、block bounds 查询）支持。

### 7.3 锚点定位

- 锚点名规则沿用上游：header 锚点正则 `h(\d+)-\d+`，组别 1–6 为标题层级（`ct_misc_utils.cc:1109-1118`，core-model §5.2）。
- v1 预留 `scroll_to_anchor(name: &str)` 入口：在当前 Document 内按锚点名/标题块定位 `BlockId` 并滚动到可视区；找不到目标时 no-op（不报错）。
- 节点链接跳转（`Node { node_id, anchor }`）：树内切换由 T4.4 接线；T4.3 只保证锚点对象与链接事件可上报。

### 7.4 与 T4.2 树选中的联动

- T4.2 树选中节点 → ct-ui 调 `ReadonlyPane::show_node(document, id)`；反向（内容区导航不回写树选中）M4 不做。
- 多选节点分节显示（`tests_multi_node` 场景）归 T5.12，M4 单节点视图。

## 8. 验收、测试与冒烟判据

### 8.1 纯函数单测（无显示环境，必须离线通过）

| 测试组 | 覆盖点 |
| --- | --- |
| `style_map` | 每个 `SpanStyle` 字段映射；节点级基底覆盖 span；`None` 继承；标题层级落到 `StyleId::heading`；sup/sub 基线偏移 |
| 颜色解析 | `#rrggbb`、48 位 `#rrrrggggbbbb` 通道取高位、alpha、非法串（空/前缀/长度/非十六进制）→ `None`；不 panic |
| `table_grid` | heavy/light 各 1 例 fixture 片段；行列不齐缺格补空；缺列宽；截断/无 cell 退化占位 |
| offset 注入 | 空节点、单块无锚点、锚点 offset 在首尾、同 offset 多对象；scalar→byte 换算一致 |
| 链接解析 | 复用 `ct-format` `LinkTarget::parse` 四类型 + `Unknown`；`to_raw` 往返 |
| 容错向量 | 超长单行文本、空文本 span、损坏 PNG 字节、LaTeX 源码截断、嵌入文件空 blob、未知 scale/family/justification token |

### 8.2 走查与冒烟（Xvfb，产物不入库）

> [O] B 阶段实际：`ct-editor` 本轮无窗口宿主（pane 未接入 ct-ui），窗口级 Xvfb 截图走查随 T4.4 外壳接线执行；本轮已完成无显示环境冒烟——13 个纯函数/模型单测 + 5 个 fixtures 逐节点集成构建测试全部通过（§8.1）。下列六条判据为 T4.4 窗口走查口径。

- fixtures 范围：`test_документ.ctb/.ctd`（覆盖全部 8 类对象 + 全样式槽）、`MULTI_NODE_TEST_FIXTURE.ctd`（codebox/table/image 重复组合）、其余可打开 fixtures 逐个节点走查。
- 冒烟判据：
  1. 全部 fixtures 打开/切换节点 **无 panic、无渲染崩溃**；进程存活 ≥ 冒烟时长；
  2. 纯文本完整：节点 `plain_text()` 与渲染文本流逐字符一致（含换行/空白/Unicode）；
  3. 样式可辨识：粗/斜/下划线/删除线/前景背景色/等宽/上下标/标题层级/缩进/对齐在截图中可区分；
  4. 对象可辨识：代码框、重/轻表格、PNG、锚点图标、LaTeX 占位、嵌入文件 chip、链接文本均可识别；
  5. 只读策略生效：无 caret；不可输入/粘贴；链接可点击；选择/复制可用；
  6. 截图存 `out/` 或 `/tmp`（D6：不入库、不进 `docs/`）；Xvfb 后端复用 `spikes/gpui_linux/run_xvfb.sh` 经验（`gpui-linux.md` §4）。
- 验收命令（B 阶段）：

```bash
export PATH="$HOME/.cargo/bin:$PATH" CARGO_NET_OFFLINE=true
cargo test -p ct-editor --offline --locked
cargo test --workspace --offline --locked
bash scripts/check.sh
# 冒烟（有显示/Xvfb 环境）：cargo run -p ct-editor -- readonly-walkthrough --fixtures <dir>
```

### 8.3 容错与边界口径

- 任何对象解析/渲染失败：退占位并继续渲染其余内容；错误经 `tracing` 记录，不 panic、不中断整节点。
- 截断上限：LaTeX/文件名/alt 文本展示长度设上限（建议 200 字符），完整值留 tooltip/数据层。
- 不做资源上限裁剪（超长文本/巨图）的性能优化；明显性能问题登记 KD，不阻塞 M4。

## 9. 依赖需求与已知差异

### 9.1 依赖请求（A0 预置，最小化原则）

| crate | 版本基线 | 落点 | T4.3 用途 | 取舍 |
| --- | --- | --- | --- | --- |
| `gpui-rich` | `=0.1.0-pre.3`（`default-features=false, features=["gpui"]`） | ct-editor | 文档模型/布局/只读视图/事件 | 已在计划 §3.1 与 workspace metadata baseline；请 A0 移入 `[workspace.dependencies]` 并加入 ct-editor |
| `gpui-kit` | `=0.10.0`（`default-features=false`） | ct-editor（经 gpui-rich 重导出 `gpui_kit`） | App/Entity/Window/div/Styled 等 GPUI 底座 | 已在 workspace dependencies（ct-ui 已用） |
| `base64` | `=0.23.1` | ct-editor | PNG → data URI | 已在 workspace dependencies（ct-storage 在用），复用同一版本 |
| `tracing` | `=0.1.45` | ct-editor | 渲染容错/降级路径日志 | 已在 metadata baseline；请 A0 移入 `[workspace.dependencies]` 并加入 ct-editor |
| `png` | `=0.18.1` | ct-editor（可选） | 读取 PNG IHDR 宽高 | 仅取尺寸；若 B 阶段确认 gpui 资产管线可回传尺寸，可移除；请 A0 先预declare 到 metadata，实现时按需采用 |

**明确不引入（T4.3 边界）**：`syntect`、`two-face`（语法高亮，T5.6）、`image`（全量解码，gpui 资产管线承担）、`arboard`（剪贴板写入，T5.9）、`open`/`rfd`（外部打开/对话框，T4.4/T5.x）、`unicode-segmentation/width/bidi`（gpui-rich 布局层已覆盖）、`zspell`/`hunspell-rs`（拼写，T5.10）、gpui-rich `equation`/`mermaid` feature。

### 9.2 已知差异 / 待登记 KD（提交 A0 汇入 `known-diffs.md`，Worker 不直接改）

| 编号（建议） | 差异 | 证据 | 处置 |
| --- | --- | --- | --- |
| KD-RO-01 | 代码框无语法高亮，纯等宽文本；语言名仅标签 | [S] `ct_codebox.cc:134-151` | 接受 M4 降级；T5.6 评估 syntect 接入 |
| KD-RO-02 | LaTeX 不编译，占位块 + 源码摘要 | [S] `ct_image.cc:411-600` | 接受；后续按决策门评估公式渲染后端 |
| KD-RO-03 | 嵌入文件 chip 不可打开/另存；blob 不解码 | [S] `ct_image.cc` EmbFile 分支 | 接受；动作归 T4.4 |
| KD-RO-04 | `invisible` 文本：gpui-rich 无不可见标志；v1 暂按常规文本渲染（B 阶段确认后定稿：改 muted 或隐藏占位） | [S] `ct_main_win_buffer.cc:301-302`；[R] | 接受临时降级；core 已冻结 bool，扩展另立任务 |
| KD-RO-05 | 48 位色按通道高位取 8 位；12 位色与上游 Pango 展示可能有微差 | [H] core-model §3.2 | 接受；语义保真优先 |
| KD-RO-06 | 上游链接单击/双击受 `doubleClickLink` 配置控制；v1 单击激活 | [S] `ct_image.cc:218-229` | 接受；配置映射归 T4.4 |
| KD-RO-07 | 表格单元格内富文本不呈现（上游持久化即为纯文本） | [S] `ct_storage_xml.cc:625-645` | 对齐上游，非缺陷 |
| KD-RO-08 | ImageAnchor 折叠/展开交互未实现，静态图标；锚点跳转预留 | [S] `ct_image.cc:240-315` | 接受；归 T4.4/T5.x |
| KD-RO-09 | 缩进边距为 pt 近似（上游 `INDENT_MARGIN=50` 设备 px） | [S] `ct_const.h:192` | 接受；走查后微调常量 |
| KD-RO-10 | 标题字号取 gpui-rich 内置标题样式，与上游 Pango 配置字号非像素一致 | [R] | 接受；M4 走查判“层级可辨识”，不做像素级对齐 |
| KD-RO-11 | 代码框固定宽高/自动resize、括号高亮、行号配置项未映射 | [S] `ct_codebox.cc:293-315,345,397-400` | 接受；归 T5.6 |
| KD-RO-12 | 表格列宽/边框 heavy/light 视觉差异为近似实现，未逐像素复刻上游 CSS | [R] | 接受；走查判“重/轻可区分” |

### 9.3 禁止项

- 不改 `ct-core`/`ct-format`/`ct-storage`/`ct-testkit` 业务代码与 fixtures；不改 `scripts/**`、`status.json`、`decisions.md`、`blockers.md`、`known-diffs.md`。
- 不在 `ct-editor`/`ct-ui` 之外的 crate 引入 `gpui*`；gpui-rich 类型不回渗 `ct-core`。
- 不写 `unsafe`/`#[no_mangle]`；不 spawn 子进程、不触网络、不读墙钟；不修改 `out/` 与上游只读参照。
- 不实现 M5 编辑能力（输入/事务/剪贴板写/对象编辑/表格编辑）；不接拼写检查、不做 LaTeX/Mermaid 编译。
- 截图/二进制/生成物不入库；`docs/` 下不放图片证据（除既有 `gpui-linux-xvfb.png` 白名单）。

## 10. 给 C（独立审查）的核对清单

1. 映射表 §3.1 每字段：core 字段 → gpui-rich 字段/取值一致；降级项与 §9.2 KD 对应；无遗漏样式位。
2. 块级对象 §4：8 类对象全覆盖；表格解析纯函数可测；图片/锚点/LaTeX/嵌文件降级路径不 panic。
3. 只读策略 §5：viewer() 开关取值正确；无 caret；无编辑入口；未注册编辑 action/输入规则。
4. 依赖 §9.1：ct-editor Cargo 仅列批准基线；未夹带 syntect/two-face/image 等；许可证由 C2 登记。
5. 边界：未越写域；未改共享文件；无 unsafe；测试可在无显示环境离线跑通。

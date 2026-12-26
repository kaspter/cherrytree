# `.ctd` XML schema、历史兼容矩阵与模型映射（T1.3，v1.0）

> 目的：冻结 `.ctd` 只读加载的物理 XML 结构、历史演进、旧文件兼容规则、与 `ct-core` 的映射、GTK buffer offset 归一化口径以及 T1.3 canonical 比对规则；T1.3、T1.4、T1.6、T1.7、T2.2 共享本文件。核心模型字段、位域与不变量以 `docs/rust/spec/core-model.md` v1.0 为准，canonical 信封/归一化以 `docs/rust/spec/canonical-dump.md` v0.1 为准。

## 0. 范围、证据与边界

**范围**：T1.3 只做单文件 `.ctd`（明文 XML）只读加载；不写 `.ctd`（T2.2）、不改任何文件、不读加密 `.ctx/.ctz`（T1.5）、不读目录型多文件（T1.6）、不实现 `ct_parser` 富文本 token 全表规范化（T1.4，T1.3 仅按 `<rich_text>`/`<codebox>`/`<table>` 的 XML 属性直接投影为 `NodeContent`/`Block`/`TextSpan`/`SpanStyle`/`AnchorObject`）。T1.3 的 `compare --fixture <ctd>` 是**最小独立真值比对**，只覆盖本文件 §5；全量 fixtures canonical harness 归 T1.7。

**证据等级**：
- `[S]` 上游 `master @ 1d4923ea`（v1.7.4 时代）源码：`git show master:src/ct/ct_storage_xml.cc`（`populate_treestore` 46–115；`get_parser` 333–365；`node_from_xml` 450–522；`create_buffer_and_widgets_from_xml`/`get_text_buffer_one_slot_from_xml` 524–598；`_add_rich_text_from_xml` 698–715；`_create_image_from_xml` 717–781；`_create_codebox_from_xml` 783–811；`_create_table_from_xml` 813–832）；`src/ct/ct_const.h`（`APP_NAME`、`RICH_TEXT_ID`/`PLAIN_TEXT_ID`、`TAG_PROPERTIES`、属性值 token）；`src/ct/ct_misc_utils.cc`（`is_str_true` 1098–1107、`is_header_anchor_name` 1109–1120、`gint64_from_gstring` 1131–1143、`stoi_or_default`/`stoll_or_default` 1145–1166、`gstring_split_to_int64` 1191–1201、`CtRgbUtil` 1551–1660）；`src/ct/ct_treestore.cc`（共享节点 `get_node_data` 1220–1261、书签 `bookmarks_add` 1598–1605）；`src/ct/ct_image.cc`（PNG/anchor/LaTeX/embfile `to_xml` 139–163/284–293/442–449/912–954、`sanitize_filename` 784–818）；`src/ct/ct_config.h`（`codeboxWidth=500`、`codeboxHeight=100`、`tableColWidthDefault=60`）；`git log master -- src/ct/ct_storage_xml.cc` 与 §2 列出的历史提交。
- `[T]` fixtures 实测（只读，位于 `crates/ct-testkit/fixtures/`）：`test_документ.ctd`、`test_pdf_unicode_link.ctd`、`MULTI_NODE_TEST_FIXTURE.ctd`。

**与上游的有意差异（T1.3 只读决策，必须在后续写路径显式处理）**：
1. 上游 `7fb5f99b` 遇到重复 `unique_id` 会自动分配新 id；T1.3 只读加载直接报 `CtdError::DuplicateNodeId`，不修改输入。
2. 上游 `6fd65746` 在 XML 解析时拒绝空 `<table>`；T1.3 将 `<table>` 原文保留在 `Table.text`（模型层不做空表校验），由 T1.4 结构化解析/ T2.2 写出时再按上游规则处理。
3. 上游 `get_parser` 会对非 UTF-8 文件先转码、对坏字符/坏 XML 做 sanitize 后重试；T1.3 仅接受 UTF-8（可带 UTF-8 BOM），非法 UTF-8 报 `InvalidUtf8`，XML 语法错误报 `Xml`，不做自动修复（见 §6）。
4. 上游 `master_id <= 0` 一律视为非共享；T1.3 同样只把 `master_id > 0` 当共享。
5. `ct-core` 契约中 `ImageEmbFile.file_name` 保存原始 `filename` 属性，不在读取期做 `sanitize_filename`；路径消毒责任在提取/导出层（对齐 `61fca359`）。

## 1. 当前 XML 结构（master @ 1d4923ea）

明文 `.ctd` 是单个 UTF-8 XML 文档，根元素固定为 `<cherrytree>`（无命名空间）。根下允许任意顺序的 `<node>` 与 `<bookmarks>` 元素，其他根级元素忽略或仅进 raw 快照。

| 元素 | 位置 | 属性（按上游写出习惯） | 子内容/语义 |
| --- | --- | --- | --- |
| `cherrytree` | 根 | 无必需属性（旧版本可能带 `version` 等，读取忽略） | 节点树森林 + 书签 + XML 声明/注释/PI（忽略） |
| `bookmarks` | 根下 | `list`（CSV 节点 id，允许 `""`） | 每个 `<bookmarks>` 的 `list` 按 `,` 拆分；上游 `MULTI_NODE` 可能只有一个空 `list=""` |
| `node` | 根下或 `node` 下（任意嵌套） | `unique_id`（必需，正整数，全局唯一）；`name`；`prog_lang`；`tags`；`readonly`；`custom_icon_id`；`is_bold`；`is_italic`；`is_underline`；`is_strikethrough`；`nosearch_me`；`nosearch_ch`；`foreground`；`ts_creation`；`ts_lastsave`；共享节点额外 `master_id` | 子元素顺序：`rich_text*`、锚定对象（`codebox`/`table`/`encoded_png`）、子 `node*`。共享非主节点（`master_id>0`）没有内容子元素，也不写节点属性（`6f8bc0ca` 起） |
| `rich_text` | `node` 下 | `justification`（可选；`left`/`center`/`right`/`fill`）；`weight`（`heavy`/`light`）；`style`（`italic`）；`underline`（`single`/`double`）；`foreground`/`background`/`link`；`scale`（`h1`..`h6`/`small`/`sup`/`sub`）；`indent`（非负整数）；`family`（`monospace`）；`strikethrough`/`invisible`（`true`/`1`，大小写不敏感） | 文本槽（含实体）直接映射为 span；文本内 `\n` 分块并保留在块文本末尾；空槽跳过 |
| `codebox` | `node` 下 | `char_offset`；`justification`；`syntax_highlighting`；`frame_width`；`frame_height`；`width_in_pixels`；`highlight_brackets`；`show_line_numbers` | 文本内容（`text_content`）存代码框文本 |
| `table` | `node` 下 | `char_offset`；`justification`；`col_min`；`col_max`；`col_widths`（CSV，如 `105,75`）；`is_light`（轻量表 `1`） | 完整 `<table ...>...</table>` XML 片段（含嵌套 `<row>`/`<cell>`）以**原始源串切片**保存在 `Table.text`；T1.3 不展开单元格 |
| `encoded_png` | `node` 下 | `char_offset`；`justification`；`anchor`（标题锚点名，`^h[1-6]-\d+$`）；`state`（`coll`/`expanded`）；`filename`；`time`；`link`；`sha256sum`（多文件用，T1.6 处理） | 文本内容按分类含义不同：header anchor/PNG/embfile 为 base64 文本；`filename=="__ct_special.tex"` 时为 LaTeX 源码原文 |

XML 实体：支持预定义实体 `amp`/`lt`/`gt`/`quot`/`apos` 与十进制/十六进制数字字符引用（如 `&#x41;`、`&#65;`）；未知命名实体报 `CtdError::Xml`。CDATA 作为原始文本参与文本内容。XML 声明、DOCTYPE、注释、处理指令被解析器接受但不进 raw DOM（`RawXmlDocument` 仅保留元素与文本节点）；`table.raw_xml` 通过 `quick-xml` 的 `Reader::buffer_position()` 从规范化后的源字符串精确切片，保留原始缩进、属性顺序、自闭合/空元素写法与实体原文。连续相邻文本（含 CDATA/实体解码后）合并为一个 `RawXmlNode::Text`。

## 2. XML schema 历史时间线与兼容矩阵

从 `master -- src/ct/ct_storage_xml.cc` 提取；更早的 `future` 分支已有旧 XML 格式，但 master 可追溯到 `551237c2` 基线。

| 提交（日期） | 变更 | T1.3 读取器处理 |
| --- | --- | --- |
| `551237c2`（2020-08-09，gtkmm 基线） | 引入 master 的 `.ctd` XML：`<cherrytree>`/`<node>`/`<rich_text>`/`<encoded_png>`/`<codebox>`/`<table>`/`<bookmarks>`；节点写 `readonly`/`is_bold`/`foreground`/`ts_creation`/`ts_lastsave`；富文本标签含 `weight/style/underline/foreground/background/family/scale/link/indent` | 作为基线格式全量支持；缺失属性走 §3 缺省 |
| `8884a73e`（2020-08-21） | 修复 XML 读 `ts_lastsave`；富文本工具栏默认 indent | `ts_lastsave` 读取；旧文件缺 `ts_lastsave` → `0` |
| `80240171`（2020-08-21） | 增加 `indent` 标签单测；避免无实际样式变化时把一个文本槽拆成多个 | `indent` 映射为 `TextSpan.style.indent`；不强制合并相邻同样式槽（保留源槽边界） |
| `7fb5f99b`（2020-11-13） | 修复 XML 中重复 `unique_id`：自动重新分配 id | T1.3 **报 `DuplicateNodeId`**（只读不修复，差异已记录 §0） |
| `51a73d9e`（2020-11-08） / `f4b21fef`（2020-11-08） | XML 读入时把带 UTF BOM / 任意编码转为 UTF-8 | T1.3 只剥离 UTF-8 BOM；其他 BOM/非 UTF-8 编码不在 T1.3 支持范围（§6） |
| `d22155e0`（2020-11-06） / `1e9c2226`（2020-11-18） | 表列宽不再强制等宽：引入 `col_widths` CSV，`col_min`/`col_max` 写默认宽度 | `Table.text` 保留含 `col_widths` 的原始 `<table>` 片段；`col_min`/`col_max` 进模型（缺省/非法/`<=0` 回退） |
| `07fbfa28`（2021-09-19） | 节点属性 `nosearch_me`/`nosearch_ch`（搜索排除） | 缺失/非法 → `false`；`true`/`1`（`is_str_true` 语义）→ `true`，映射到 `IsRoBits`/`LevelBits` 对应位（以 core-model 为准） |
| `82143b72`（2022-03-30） | 支持 LaTeX 公式：`encoded_png filename="__ct_special.tex"`，其文本是 LaTeX 源码 | 分类为 `ImageLatex`，`latex=text_content`，**不做 base64 解码** |
| `716cb517`/`6628e886`/`e6b191a8`（2022-12） | 轻量表（`is_light="1"`）与重/轻表两条代码路径；改写 `<table>` 属性与内部结构 | `is_light` 为 `is_str_true` → `TableLight`，否则 `TableHeavy`；原文保留在 `Table.text` |
| `6f8bc0ca`（2024-02-18） | 共享节点：`node` 增 `master_id`；写共享节点时 `master_id>0` 且不写节点数据属性/内容；读取按 master 克隆数据 | `master_id>0` → 共享节点，延后解析并克隆 master 的 `NodeData`/`NodeContent`；支持链式共享与 master 在后；缺失/环报错（§4.2） |
| `6fd65746`（2026-09-13） | XML 解析阶段拒绝空表（`populate_table_matrix` 失败） | T1.3 原文保留不拒绝空表（差异，§0/§6） |
| `61fca359`（2026-10-31） | 嵌入文件名防路径穿越：`sanitize_filename` | 读取期 `file_name` 保留 XML `filename` 原文；消毒在提取/导出层（§6） |
| `4902af45`（2026-11-29） | 节点属性 `is_italic`/`is_underline`/`is_strikethrough` | 读取并映射 `IsRoBits` bit27/28/29；旧文件缺属性 → `false` |
| `5cb20c93`（2026-11-27） | 畸形 XML 属性容错：`stoi_or_default`/`stoll_or_default` 替换 `std::stoi` | 宽度/偏移/时间等数值属性按容错函数缺省；base64 非法仍报错 |
| `5f3fe692`（2026-12-17） | 改进编码检测与文本导入编码选择 | T1.3 只接受 UTF-8（见 §6） |
| `9b9575e0`/`e16edcb8`（2024–2025 多文件） | `.ctd` 单文件 `encoded_png` 可带 `sha256sum`（多文件存储引用外部文件） | T1.3 忽略 `sha256sum` 数据引用；`encoded_png` 文本为空时 blob 为空；多文件解析归 T1.6 |

**旧文件兼容矩阵（T1.3 读取器决策）**：

| 输入形态 | 上游行为 | T1.3 行为 |
| --- | --- | --- |
| 节点缺 `prog_lang` 或为空 | `RICH_TEXT_ID`（`custom-colors`） | `NodeData.syntax = "custom-colors"`；`plain-text` 保留 |
| 节点缺 `is_italic`/`is_underline`/`is_strikethrough`（`MULTI_NODE_TEST_FIXTURE.ctd` 等旧 fixture） | 默认 false | 对应 bit 为 0，不报错 |
| 节点缺 `ts_creation`/`ts_lastsave` 或非法 | `gint64_from_gstring` 返回 0 | `0` |
| 节点缺 `readonly`/`is_bold`/`nosearch_me`/`nosearch_ch` | `is_str_true` false | false |
| `rich_text` 缺 `justification` 或未知 | 默认左侧 | `Block.justification = None`（`None` 代表上游默认 left）；显式 `left` 保留 `Some(Left)` |
| `rich_text` 空文本（含只有属性无文本的槽） | 不产生可见文本 | 跳过该槽，不生成 block/span |
| `codebox` 缺/非法/`<=0` 的 `frame_width`/`frame_height` | 回退配置 `codeboxWidth=500`/`codeboxHeight=100` | `500`/`100` |
| `codebox` 缺或空 `syntax_highlighting` | 回退 `plain-text` | `"plain-text"` |
| `table` 缺/非法/`<=0` `col_max` | 回退 `tableColWidthDefault=60` | `col_max=60`；`col_min` 缺失/非法/`<=0` 回退为 `col_max` |
| `encoded_png` 有 `anchor` | 识别标题锚点；`state=="coll"` 折叠，其余展开 | `anchor` 非空且匹配 `^h([1-6])-\d+$` → `ImageAnchor{state: Coll if state=="coll" else Expanded}`；`anchor` 非空但不匹配 header 正则 → `ImageAnchor{state: None}`（core-model §8 语义） |
| `filename=="__ct_special.tex"` | LaTeX，文本源码 | `ImageLatex`；不 base64 解码 |
| `filename` 非空（且非 LaTeX） | 嵌入文件，文本 base64；time 默认 0 | `ImageEmbFile`；base64 去空白后解码；`time` 缺失/非法 → 0；保留原始 `file_name` |
| 其余 `encoded_png` | PNG 图片；文本 base64；link 可带 `webs http://...` | `ImagePng`；base64 去空白后解码；`link` 保留原始非空字符串 |
| `base64` 文本为空 | 空 blob | `Vec::new()`，不报错 |
| `base64` 非法（非空且含非字母表字符/长度非法） | 上游可能得到空或截断结果 | T1.3 报 `CtdError::InvalidBase64` |
| `bookmarks list` 空/含非法 token/`<=0`/重复 | 逐个 `bookmarks_add`，重复跳过 | 按 `,` 拆分，trim，跳过空/非法/`<=0`，去重保序；`sequence` 从 1 递增 |
| 根外非空白文本、多个根、未闭合/错配标签 | libxml 报错或重试 sanitize | `CtdError::Xml` / `InvalidRoot`，不自动修复 |
| UTF-8 BOM | 接受 | 剥离后解析 |
| UTF-16/非 UTF-8 编码 .ctd | `convert_if_not_utf8` 转码 | 报 `CtdError::InvalidUtf8`（T1.3 明确不支持，见 §6） |

## 3. 解析器、错误与无损快照

**入口**：`ct_storage::ctd::{load_ctd, parse_ctd_bytes, parse_ctd_str}`。
- `load_ctd(path)` 读文件字节 → `parse_ctd_bytes`；文件读取失败 `CtdError::Io`。
- `parse_ctd_bytes`：`std::str::from_utf8`（先去 UTF-8 BOM）→ `CtdError::InvalidUtf8`；再 `parse_ctd_str`。
- `parse_ctd_str`：`quick-xml 0.43` 事件解析，维护元素栈；`Event::Start`/`Event::Empty` 建节点，`Event::End` 闭合并校验名称匹配；`Event::Text`/`CData` 解码、`GeneralRef` 展开实体；`Decl`/`Comment`/`PI`/`DocType` 忽略；根必须是 `cherrytree` 且恰好一个根、根外只能有空白文本。`<table>` 元素在闭合（或空元素）时用 `Reader::buffer_position()` 截取 `raw_xml`。
- raw DOM 类型：`RawXmlAttribute { name, value }`、`RawXmlNode::{Element(RawXmlElement), Text(String)}`、`RawXmlElement { name, attributes, children, raw_xml: Option<String> }`、`RawXmlDocument { root }`；`elements()`/`attr()`/`text_content()` 为只读便利访问器。
- `CtdLoadResult { document: Document, raw: RawXmlDocument }`。`document.source` 为 `StorageKind::Ctd`（单文件明文）。

**错误类型 `CtdError`（11 类）**：

| 变体（精确字段） | 触发条件 |
| --- | --- |
| `Io { path: PathBuf, source: io::Error }` | 读文件失败 |
| `InvalidUtf8(String)` | 输入不是合法 UTF-8（含非 UTF-8 BOM/旧编码）；payload 为 UTF-8 校验错误文本 |
| `Xml(String)` | 未闭合/错配标签、未知实体、XML 语法错误、根外非空白文本、多个根等 |
| `InvalidRoot { found: String }` | 文档根不是 `<cherrytree>`；`found` 为实际根元素名 |
| `InvalidNodeId(i64)` | `<node>` 缺 `unique_id`、非整数值、`<=0`（解析失败的数值位置填 0 或原始负值） |
| `DuplicateNodeId(i64)` | 两个节点 `unique_id` 相同（T1.3 选择报错，不自动改号） |
| `MissingMaster { node_id: i64, master_id: i64 }` | `master_id>0` 但找不到 master 节点；`node_id` 为引用它的共享节点 id |
| `SharedMasterCycle(i64)` | 共享链成环（含自指）；payload 为首次回到的节点 id |
| `InvalidAnchorOffset { node_id: i64, offset: usize, text_len: usize }` | 归一化后的锚点 offset 仍大于最终文本 scalar 数，或缺失/非法 offset 默认值超过文本长度；`offset` 为归一化值 |
| `InvalidBase64 { node_id: i64, offset: usize, message: String }` | `encoded_png` 文本（anchor 路径不读 blob；PNG/EmbFile 路径）base64 解码失败；`offset` 为归一化 offset，`message` 为解码器错误文本 |
| `Core(CoreError)`（`#[from]`） | 模型构造失败（当前树/书签 `append_child` 等不变量） |

`CtdError` 实现 `Display`/`Error`/`From<CoreError>`；错误消息不包含输入的整段原文（仅包含诊断用 id/offset/短解码错误信息）。

## 4. 到 `ct-core` 的模型映射

### 4.1 文档与节点树

- `Document.tree`：`NodeId::ROOT(0)` 为合成根；对根下每个 `<node>` 以及每个 `<node>` 的子 `<node>`，按 XML 出现顺序 `append_child(parent, child)`；`children` 的 1-based `sequence` 由树位置派生（`NodeTree::append_child` 语义）。
- 根下 `<bookmarks>` 不参与树；`Document.bookmarks` 按根下出现顺序收集（详见 §4.5）。
- 每个节点保存 `shared_master_id: Option<NodeId>`：`parse_master_id` 仅接受 `master_id > 0`（缺失/非法/`<=0` → `None`）。

### 4.2 节点数据（非共享节点）

| XML 属性 | `NodeData` 字段 / 位域 | 解析规则 |
| --- | --- | --- |
| `name` | `name: String` | 原样，缺省 `""` |
| `prog_lang` | `syntax: String` | 缺省/空 → `"custom-colors"`（`RICH_TEXT_SYNTAX`）；`plain-text` 原样 |
| `tags` | `tags: String` | 原样，缺省 `""` |
| `readonly` | `is_readonly: bool`（`is_ro_bits` bit0） | `is_str_true`（`true`/`1`，大小写不敏感） |
| `custom_icon_id` | `custom_icon_id: u32`（`is_ro_bits` bit1..32，编码为 32 位 icon id 左移 1 位） | `parse_gint64_from_gstring`（对齐上游 `g_strrstr(raw, "0x")`）：字符串中出现小写 `0x` 时按 16 进制解析（可带符号、可选 `0x`/`0X` 前缀），否则按 10 进制；`as u32` 截低 32 位（上游只用低 24 位）；非法/缺失 → 0 |
| `is_bold` | `is_bold: bool`（`is_richtxt_bits` bit1） | `is_str_true`；旧文件缺失 → false |
| `is_italic` | `is_italic: bool`（`is_richtxt_bits` bit27） | `is_str_true`；旧文件缺失 → false |
| `is_underline` | `is_underline: bool`（`is_richtxt_bits` bit28） | `is_str_true`；旧文件缺失 → false |
| `is_strikethrough` | `is_strikethrough: bool`（`is_richtxt_bits` bit29） | `is_str_true`；旧文件缺失 → false |
| `nosearch_me` | `exclude_me_from_search: bool`（`level_bits` bit0） | `is_str_true`；缺失 → false |
| `nosearch_ch` | `exclude_children_from_search: bool`（`level_bits` bit1） | `is_str_true`；缺失 → false |
| `foreground` | `foreground_rgb24: Option<Rgb24>`（`is_richtxt_bits` bits2..26：set bit2 + RGB24） | 属性缺失/空串 → `None`（未设置前景色）；非空则 `Some(parse_rgb24_any(value))`。`parse_rgb24_any`：`#rrrrggggbbbb` 每通道 16 位取高字节；`#rrggbb` 直接；`#rgb` 每通道左移重复半字节扩展；缺 `#`/非法 → 0（显式黑色 `Some(0)`）。不解析 CSS 颜色名/`rgb(...)`（上游 `.ctd` 写 `#...` 十六进制） |
| `ts_creation` | `ts_creation: i64` | `gint64_from_gstring` 风格；缺失/非法 → 0 |
| `ts_lastsave` | `ts_last_save: i64` | 同上；旧文件缺失 → 0 |
| `master_id` | 节点 `shared_master_id: Option<NodeId>` | 见 §4.3；共享节点不读取/覆盖 `NodeData` 属性 |

**位域派生**：`NodeData::is_ro_bits()` 打包 `is_readonly` + `custom_icon_id`（对应 `.ctb` `node.is_ro`）；`NodeData::is_richtxt_bits()` 打包 `is_rich` + `is_bold` + `foreground_rgb24`（set bit2 + RGB 放置 bits3..26）+ `is_italic`/`is_underline`/`is_strikethrough`（对应 `.ctb` `node.is_richtxt`）；`NodeData::level_bits()` 打包 `exclude_*`（对应 `.ctb` `node.level`）。具体位布局与 `core-model.md` v1.0 一致；T1.3 不重复定义，只保证上述 bool/Option 值正确。

### 4.3 共享节点解析

- 第一遍：遍历所有 `<node>`，解析 id/树/原始字段，共享节点（`master_id>0`）创建占位条目（`shared_master_id=Some(master)`，节点自身不解析内容子元素），非共享节点直接投影 `NodeData`/`NodeContent`。
- 第二遍：对所有共享节点 `resolve_shared`：
  - `cur = start`；沿 `master_id` 追踪到非共享 master；路径中出现已访问 id → `SharedMasterCycle(cur)`；追踪中 master 不存在 → `MissingMaster { node_id: cur, master_id }`；链深保护与环检测同义（路径集合）。
  - 找到非共享 master 后，把 master 的 `NodeData` 与 `NodeContent` **整体 clone** 到共享节点；共享节点保留自己的 `id` 与 `shared_master_id`，树位置/children 仍属于共享节点自身（上游语义）。
  - 支持 master 出现在共享节点之后（forward ref）及多级链（`2 -> 1 -> 5`）；`2` 的最终内容来自 `5`。
- 树上共享节点可有自己的子节点；其 `children` 与 `shared_master_id` 独立保存，不被 clone 覆盖。
- 根 `<node>` 列表与嵌套顺序决定树；`NodeContent.anchors` 的共享克隆不在 canonical compare 中重复计数（见 §5）。

### 4.4 节点内容（`rich_text`、锚定对象）

`NodeContent` 的构造按节点内 XML 子元素出现顺序单遍扫描，文本槽累积 `text_chars`（Unicode scalar 数），锚定对象按 §4.4.3 归一化 offset：

1. **`<rich_text>`**：
   - 读取 `text_content`（含实体/CDATA 解码，包含缩进文本？**只取该元素自身文本节点**；上游 XML 在元素内只有文本，`text_content` 即槽文本）。
   - 空文本 `""` → 跳过，不生成 block，不推进 `text_chars`。
   - 按 `\n` 做 **inclusive** 拆分（`split_inclusive('\n')`）：每个片段成为一个 `Block` 的贡献；片段末尾的 `\n` 保留在文本中。上一槽文本若无换行结尾，则同一 block 继续追加 span；遇到以 `\n` 结尾的片段则关闭当前 block。
   - **块 justification**：维护当前 open block 的 `justification: Option<Justification>`。对槽拆分出的每个片段：若当前 block 尚无显式 justification（`None`），且该 `<rich_text>` 槽带合法显式 `justification` 属性（`left` 保留为 `Some(Left)`），则立即采用该值；若 block 已确定为 `Some(...)`，后续槽不覆盖；若当前槽无显式值，则 block 维持 `None`（上游默认 left）。片段以 `\n` 结尾时结束当前 block（justification 被取走并复位），下一片段以 `None` 重新开始，可再次由所在槽的显式 justification 赋值。注意：实现按“当前 block 内第一个出现的显式 justification”确定整块，不表达同块内局部槽的 justification 变化（上游 GTK paragraph tag 语义的块级近似；T1.4 如需精确对齐应细化）。
   - **SpanStyle 属性映射**（属性值空字符串视为未设置；未知值忽略/按缺省）：
     - `weight="heavy"` → `weight: Some(Weight::Heavy)`；其余/缺省 → `None`（normal）。`style="italic"` → `italic=true`。`underline="single"` → `underline=true`；`"double"` 等其余值 → `false`（`ct-core` v1.0 的 `SpanStyle.underline` 为 bool，仅承载 single；double 支持待 T1.4/core 版本升级）。`strikethrough`/`invisible` 为 `true` 或 `1`（大小写不敏感）→ 对应 bool；其他值→ false。
     - `scale`：`h1`..`h6` → `Some(TextScale::H1..H6)`，`small` → `Small`，`sup` → `Sup`，`sub` → `Sub`，缺省/未知 → `None`（normal）。
     - `indent`：非负十进制 `u32` → `Some(n)`（`parse_i64_opt` 后 `u32::try_from`，用 `+` 可选前缀）；缺省/空/非法/负值 → `None`。
     - `family="monospace"` → `Some(FontFamily::Monospace)`，缺省/未知 → `None`（sans/default）。
     - `foreground`/`background`/`link`：属性非空则原样字符串存入 `SpanStyle.{foreground, background, link}`（不做 RGB 解析、不校验 link 格式；T1.4 再做结构化 link 解析）；空/缺省 → `None`。
   - 每个文本片段生成一个 `TextSpan { text: 片段原文, style }` 追加到当前 block；相邻同样式槽**不自动合并**（保留 XML 槽边界，canonical compare 用扁平 `plain_text` 比较，不依赖槽合并；T1.4 负责规范化合并策略）。

2. **`<codebox>`**：
   - `text = text_content` 原样（不过 XML 实体外的额外换行裁剪；上游代码框文本由 XML 文本直接写入）。
   - `syntax = syntax_highlighting`；缺省/空 → `"plain-text"`。
   - `width`：`frame_width` 解析为 `i32`，缺失/非法/`<=0` → `500`；`height`：`frame_height` 同规则 → `100`。
   - `width_in_pixels`/`highlight_brackets`/`show_line_numbers`：`is_str_true`（`true`/`1`，大小写不敏感），缺省 false。
   - `justification`：缺失/未知 → `Justification::Left`。

3. **`<table>`**：
   - `is_light` 为 `is_str_true` → `TableLight(Table)`，否则 `TableHeavy(Table)`（`is_light="1"` 或 `"true"` 均为轻量）。
   - `Table.text` = `RawXmlElement.raw_xml` 的**精确原始切片**（包含 `<table ...>` 到 `</table>` / `<table .../>` 的全部字符，含缩进/属性顺序/内部 XML；不能重建序列化）；若 `raw_xml` 意外缺失则退化为空串（仅防御，正常解析路径必有）。
   - `col_max`：缺失/非法/`<=0` → `60`；`col_min`：缺失/非法/`<=0` → `col_max`（否则为正整数原值）。
   - 不展开 `col_widths`/行/单元格；空表不拒绝（§0 差异）。

4. **`<encoded_png>` 分类顺序（先 anchor，再 filename，再 PNG）**：
   1. `anchor` 属性非空（原值非空，不 trim）：
      - `anchor_name = anchor` 原值；
      - 优先级：先判 `anchor` 非空 → `ImageAnchor`（带 anchor 的对象不再看 filename，因此不会被误判为 LaTeX/文件/PNG；上游 anchor 对象也不写 filename）；
      - `state`：若 `is_header_anchor_name(anchor)`（`^h([1-6])-\d+$`）且 `state == "coll"` → `Collapsed`；若匹配 header 正则但 `state` 非 `"coll"` → `Expanded`；若不匹配 header 正则 → `None`（core-model §8 语义）。
      - 不读取文本 blob（即使有也忽略），不报 base64 错。
   2. 否则 `filename == "__ct_special.tex"` → `ImageLatex { latex: text_content }`；**不做 base64**。
   3. 否则 `filename` 非空 → `ImageEmbFile { file_name: filename 原文, data: base64_decode(text_content), time: parse_i64_or_default(time_attr, 0) }`。
   4. 否则 → `ImagePng { png: base64_decode(text_content), link: link 属性原值（缺省 ""） }`。
   - base64 解码：先移除所有 ASCII 空白（空格、`\r`、`\n`、`\t` 等），空串 → 空 `Vec`；用 `base64::engine::general_purpose::STANDARD` 严格解码，非法报 `InvalidBase64 { node_id, detail }`；**不做 URL-safe 兼容、不自动补 `=`**（上游 XML 文本按标准 base64 写出；多文件或旧文件若不同则报错，待 T1.6/T1.7 证据再调整）。
   - `justification`：缺失/未知 → `Left`。
   - `time`：缺失/非法 → 0；有符号整数按十进制（`gint64_from_gstring` 风格）。

#### 4.4.1 GTK buffer offset 语义与归一化（关键）

**事实（fixture 实测 + 上游 `create_buffer_and_widgets_from_xml` 行为）**：`.ctd` 的 `char_offset` 是 GTK `TextBuffer` 的 iterator offset；在 XML 中，每个先前出现的锚定对象（`codebox`/`table`/`encoded_png`）在 GTK buffer 中占 **1 个字符位置**（widget anchor char），而 `ct-core` 的 `NodeContent.char_len()` / `Block`/`Span` 只统计文本 span 的 Unicode scalar 数，不含锚点占位，且 `core-model.md` 不变量要求 `anchors.offset <= char_len()`。

**T1.3 归一口径**：按节点内 XML 子元素出现顺序（即上游 buffer 构造顺序）遍历时维护 `anchor_count`（此前已遇到的锚定对象数量；`rich_text` 不改变它）：

- 对每个锚定对象的 `raw_offset`：
  - 若 XML 有合法非负整数 `char_offset`：`raw = parse_non_negative_i64(attr)`；
  - 若缺失/非法/负值：上游 `g_file_get_contents` 后 `stoi_or_default` 缺省为当前 buffer 长度（此前文本字符数 + 此前锚点数），实现默认 `raw = text_chars_so_far + anchor_count`；
  - **归一化**：`normalized = raw.saturating_sub(anchor_count)`（`usize`，`i64` 先转非负）。
- 锚定对象记录归一化 offset；`anchor_count += 1`；`text_chars` 不变（只有 `rich_text` 文本增加）。
- 扫描结束后校验：每个锚定对象 `normalized <= final_text_chars`，否则 `InvalidAnchorOffset { node_id, kind, offset: normalized, text_len: final_text_chars }`（错误里的 `offset` 为归一化值）。归一化后的 anchors 按 `char_offset` 稳定排序（`sort_by_key` 保序）后写入 `NodeContent.anchors`（XML 中同 offset 的顺序保持）。
- 说明：`raw.saturating_sub(anchor_count)` 对异常小 raw 值会夹到 0（不报错）；上游没有归一化概念，负偏移通常被上游当 0 处理；T1.7 可对照 oracle 调整更严格规则。

**fixture 实测证据**：

| fixture / 节点 | XML 原始 `char_offset`（文档顺序） | `prior_anchors` | 归一化 offset | 文本长度 |
| --- | --- | --- | --- | --- |
| `test_документ.ctd` node5 | 28, 39, 49, 51, 61, 79, 98 | 0,1,2,3,4,5,6 | 28, 38, 47, 48, 57, 74, 92 | 201 |
| `MULTI_NODE_TEST_FIXTURE.ctd` node2 | 18, 28, 38 | 0,1,2 | 18, 27, 36 | 37 |

说明：`MULTI_NODE` node2 的原始最后一个 offset 38 大于文本长度 37；若不做归一化会误判越界并拒绝官方 fixture。

**下游约束（T1.4/T1.7/T2.2 必须遵守）**：
- `.ctd` 写出时必须做**逆变换**：对第 `k` 个锚定对象（0-based，按节点内容顺序），XML `char_offset = normalized_offset + k`；否则写出的文件被上游打开会锚点错位。
- `.ctb` 的 `node.txt` 是同一富文本 XML 存储格式，SQLite 各 `codebox/grid/image` 表的 `offset` 也是 GTK buffer offset（包含此前 anchored widget 占位）。**T1.2 当前直接保留 `.ctb` 原始 SQLite offset（未解析 `node.txt`）**；T1.4 解析 `.ctb` `node.txt` 富文本时必须像本任务一样用 placeholder 扣除归一化（或 T1.7 compare 时统一口径），不能直接拿 SQLite raw offset 与 `NodeContent.char_len()` 校验。
- `.ctd` 的 `<rich_text>` 槽边界与锚定对象在 XML 中出现的相对顺序即上游 buffer 顺序；T1.4 若重构 `NodeContent`，不得改变锚定对象相对顺序的语义（同 offset 保序）。

### 4.5 书签

- 只处理根元素下直接子 `<bookmarks>`（`raw.root.elements()` 中 name=="bookmarks" 的全部）；节点内部的 `<bookmarks>` 不处理（上游只在根写）。
- 对每个 `list` 属性按 `,` 拆分并 trim；跳过空串、非十进制整数、`<=0`；已出现过的 `NodeId` 跳过（`HashSet` 去重，保留首次出现顺序）；`sequence` 从 1 开始全局递增（跨多个 `<bookmarks>` 元素连续递增）。
- `list=""` 或缺失 → 不产生条目（`MULTI_NODE_TEST_FIXTURE.ctd` 结果为空 Vec；`test_документ.ctd` 为 `[(NodeId(1),1),(NodeId(2),2)]`）。
- 不校验书签引用的节点是否存在于树中（上游 `bookmarks_add` 也不校验；悬空 id 保留）。

## 5. T1.3 canonical compare 口径（`ct-testkit compare --fixture <ctd>`）

`compare_ctd_fixture(fixture, path, with_timestamps)` 在 `crates/ct-testkit/src/compare_ctd.rs` 实现，**真值侧独立于读取器**：自己用 `quick-xml` 做事件 DOM 解析和直接 XML 投影（不复用 `ct-storage::ctd` 的投影结果），仅对比时使用 `ct-core` 模型类型的 loaded 快照。

CANONICAL 顶层结构（与 `.ctb` canonical 同形）：`storage_kind="ctd"`、`nodes`（仅**非共享节点**，镜像 `.ctb` `node` 表不含共享节点行）、`codeboxes`、`grids`、`images`、`children`（全部节点，含共享节点；`sequence` 1-based，按 `node_id` 排序）、`bookmarks`（按 `sequence`）。

- `nodes[].txt`：`NodeContent` 扁平文本（所有 block 的 span 文本拼接；**不含** `<rich_text>` XML 标签/属性、不含锚点占位）。T1.3 不比较 span 级样式/canonical 富文本 token（T1.4/T1.7 扩展）；`test_документ.ctd` 中换行/纯文本经该口径对齐 truth 的直接文本投影。
- `nodes[].is_ro` / `is_richtxt` / `level`：canonical 为对象，分别包含 `raw`（`is_ro_bits().bits() as i64` / `is_richtxt_bits().bits() as i64` / `level_bits().bits() as i64`）以及解码出的可读字段（`custom_icon_id`/`is_readonly`；`is_bold`/`is_italic`/`is_underline`/`is_strike`/`foreground_set`/`foreground_rgb24`/`is_rich`；`exclude_child_from_search`/`exclude_me_from_search`）。truth 侧独立按同一 bit layout 从 XML 属性直接算得，不调用 `ct-core` 位域构造函数。
- `nodes[].has_codebox/has_table/has_image`：根据该节点 `NodeContent.anchors` 是否存在对应 `AnchorKind` 计算。
- `nodes[].syntax/tags`：模型字段原值（旧缺省 `custom-colors`）。
- `codeboxes`/`grids`/`images`：仅来自**非共享节点**（共享节点 clone 自 master 的 anchors 不能再计入，否则 `test_документ.ctd` 会得到 codeboxes 2 vs truth 1、grids 4 vs 2、images 8 vs 4；这是已修复的实测问题）。每项含 `node_id`、归一化 `offset`、`justification`（归一化为小写 `left/center/right/fill`）。
  - `codeboxes`: `txt`、`syntax`、`width`、`height`、`width_in_pixels`、`highlight_brackets`、`show_line_numbers`。
  - `grids`: `txt`（精确原始 `<table>` XML 片段）、`col_min`、`col_max`、`is_light`（bool；truth 侧由 `is_str_true` 得）。
  - `images`: `kind`（`png`/`anchor`/`embfile`/`latex`）、`anchor`、`state`（`collapsed`/`expanded`/`none`）、`filename`、`link`、`blob_sha256`、`blob_len`（文件/PNG 原始字节；anchor 无 blob 置 null/空约定；truth 同口径）、`time`（`<TS>` 除非 `--with-timestamps`）。
- `images[].link`：`ImageAnchor` collapsed 时 canonical 输出 `"state:coll"`（否则 `""`，expanded/none 用空串由 `state` 字段区分）；`ImagePng` 保留原始 `link`；`ImageEmbFile`/`ImageLatex` 空串。truth 使用完全相同的 canonical 投影。
- `--with-timestamps` 时 `ImageEmbFile.time` 输出整数，否则归一为 `"<TS>"`。
- 差异以 JSON Pointer 路径报告（`diff_values` 从 `compare.rs` 暴露为 `pub(crate)`），`exact=true` 当且仅当 `difference_count==0`。

**T1.3 验收实测**（三份 fixture，无论是否 `--with-timestamps`）：`exact=true, difference_count=0`（详见 `docs/rust/reports/T1.3.md` 与 `verify-T1.3.md`）。

## 6. 下游约束、已知边界与 TODO

1. **T1.4 富文本规范化**：T1.3 的 `Block`/`TextSpan` 直接按 `<rich_text>` 槽投影，尚未实现上游 `ct_parser*.cc` 全 token 表（如 `link` 属性 `webs ` / `file ` / `fold ` / `node ` 结构化解析、`invisible` 等全部 token 的边界、空槽合并/拆分策略、`indent` 栈式语义）。T1.4 必须保持 `Block`/`TextSpan` 字符覆盖与纯文本拼接不变，并补齐 `docs/rust/spec/richtext-markup.md`；若 T1.4 改变兼容边界，需回归本文件 §4.4 的 fixture 文本级断言与 §5 compare。
2. **`.ctb` offset 归一化**：见 §4.4.1 下游约束；T1.2 的 `.ctb` 读取器当前保留 raw SQLite offset，T1.4/T1.7 必须处理 `node.txt` 占位扣除，不能将 raw offset 直接与 `NodeContent.char_len()` 比较。
3. **非 UTF-8/损坏 XML 恢复**：T1.3 明确拒绝非 UTF-8（`InvalidUtf8`）和 malformed XML（`Xml`），不实现上游 `51a73d9e`/`f4b21fef`/`5f3fe692` 转码与 `42c252a1`/`93378ea5` sanitize；若后续要求打开旧编码/hack 文件，应在独立任务中加编码检测（`encoding_rs` baseline 已有）与恢复策略，并补对应 fixture。
4. **多文件 `.ctd`**：T1.6 需要解析 `encoded_png` 的 `sha256sum` 引用并读取同目录数据文件；T1.3 只处理单文件内嵌 base64 文本，`sha256sum` 属性保留在 raw 快照但模型不解析。
5. **嵌入文件名安全**：读取模型保留原始 `filename`；任何落盘提取/导出路径必须调用上游等价的 `sanitize_filename`（剥离目录分隔符、`..` 等，见 `61fca359` 与 `ct_image.cc` 784–818），防止任意本地文件读写。
6. **空表/重复 id**：T2.2 写出前如需对齐上游 `6fd65746` 的空表拒绝与 `7fb5f99b` 重复 id 重编号，必须在写路径显式实现并新增测试；只读 T1.3 不改输入语义。
7. **表格结构化**：T1.3 只保存 `<table>` 原文；T1.4/后续表格模型若需要行列访问，应从原始片段解析并保持往返字节级一致（属性顺序、缩进、`col_widths` 原样）。
8. **canonical 升级**：T1.3 compare 的 `storage_kind="ctd"` 使用 `.ctb` 同形顶层但 `nodes[].txt` 为扁平文本；T1.4/T1.7 统一进入 `docs/rust/spec/canonical-dump.md` 的完整 canonical schema 时，需保留本文件 §5 的 truth 独立性（独立 XML parser）与共享节点去重口径，并补充 span 级/表格单元格/富文本 token 的比较。
9. **安全边界**：`ct-storage` 禁止 `unsafe`、禁止写文件；`.ctd` 读取只做内存解析与 base64 解码，不对解压后数据大小做配额限制（后续 T1.5/T1.7/CLI 可加资源上限，属于安全加固任务）。
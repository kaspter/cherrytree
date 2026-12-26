# 富文本标记（storage markup ↔ 规范化 IR）规格（v1.0，T1.4）

> 状态：**spec v1.0**（T1.4，2026-12-27）。写域：`crates/ct-format/**`、本文件。
> 上游基线：`giuspen/cherrytree` `master @ 1d4923ea`（2026-12-24）；本文件所有上游断言均以仓库内 `git show master:src/ct/...` 取证。
> 本规格与任务卡 `docs/rust/plan/tasks/T1.4.md` 的「公开 API 契约」「规范化规则」逐条同口径；core 型号字段冻结，本任务不改 `ct-core`。

## 0. 范围、证据等级、复现命令与边界

### 0.1 范围

- 输入：CherryTree **storage markup** —— 节点富文本 XML（`.ctd` 中 `<node>` 的 `<rich_text ...>…</rich_text>` 槽序列；`.ctb` `node.txt` 中 `<?xml …?><node><rich_text>…</rich_text></node>` 文档；`CtDocumentBuilder` 生成的 `<root><slot><rich_text>` 包装）。
- 输出：`ct_core::NodeContent { blocks, anchors: vec![] }`（`Block`/`TextSpan`/`SpanStyle`）的规范化 IR；以及从 IR 规范化回写 markup 的渲染函数。
- 本任务只覆盖**文本槽**：`codebox` / `table` / `encoded_png` 等非文本锚定元素在解析时忽略其内部文本，其模型归属 T1.3/T1.7；锚点对象解析、offset 归一化、`.ctb` SQLite、导入语法（Markdown/纯文本/HTML 解析 token）均不在本任务内。

### 0.2 证据等级

| 标记 | 含义 |
| --- | --- |
| [H] | 计划/既有规格文档：`REIMPLEMENTATION_PLAN.md` §8/§10/附录 A、`core-model.md` §4、`ctd-schema.md` §4.4/§6 |
| [S] | 上游源码：`git show master:src/ct/ct_*.cc/h` |
| [T] | fixtures 实测：`crates/ct-testkit/fixtures/*.ctd`、`*.ctb`（`python3` 标准库独立扫描，不复用 Rust 实现代码） |
| [O] | 原版 CLI oracle（T0.4 产物，本规格不依赖其输出） |

### 0.3 复现命令（仓库根目录执行）

```bash
# 上游常量与属性顺序
git show master:src/ct/ct_const.h | sed -n '42,45p;136,160p;163,180p;229,250p'
# builder 动作 → 属性 token
git show master:src/ct/ct_parser.cc | sed -n '41,49p;67,216p'
# 序列化/反序列化槽边界
git show master:src/ct/ct_storage_xml.cc | sed -n '557,598p;669,715p'
# 断槽规则、link 解析/回写、http 补全
git show master:src/ct/ct_misc_utils.cc | sed -n '367,440p;740,870p;1317,1322p'
# 属性合法值语义
git show master:src/ct/ct_main_win_buffer.cc | sed -n '240,385p'
git show master:src/ct/ct_image.cc | sed -n '337,346p'
# 导入 token schema（T3.5 边界）
git show master:src/ct/ct_parser_md.cc | sed -n '36,197p'
git show master:src/ct/ct_parser_html.cc | sed -n '250,377p'
# fixtures 独立扫描（脚本位于 gitignored 的 out/ 目录，可直接重跑）
python3 out/t14_scan.py
```

### 0.4 与 T1.3 直接投影的边界 [H]

- T1.3（`ctd-schema.md` §4.4）把每个 `<rich_text>` 槽**直接**投影为一个 `TextSpan`：不合并跨槽相邻同样式文本、`justification` 暂留在槽级、link 保留原始串。T1.4 在 T1.3 投影之上做规范化：块内合并、`justification` 上提到 `Block`、link 结构化解析、规范化回写。
- 两任务共享同一不变量：全部 `rich_text` 文本拼接必须等于节点可搜索文本（`plain_text()` 逐字节/逐字符一致，含换行、空白、Unicode）；锚定对象相对顺序与 offset 语义由 T1.3/T1.7 负责，T1.4 不得改变。
- T1.4 不得导致 T1.3 既有 `compare`/单测回归；不得改动 `ct-storage`、`ct-testkit` 业务代码与 fixtures。

---

## 1. storage markup 语法 [S][T]

### 1.1 包装层级

上游 `CtDocumentBuilder::_build_root_el()` 生成的文档树为（`ct_parser.cc:41–49`）：

```
<root>
  <slot>
    <rich_text attr="…">…文本…</rich_text>
    <rich_text …>…</rich_text>
    …
  </slot>
</root>
```

实际持久化形态（[T]）：

- `.ctd`：顶层 `<cherrytree>`，每个 `<node>` 的直接子元素即槽序列（`rich_text`/`codebox`/`table`/`encoded_png`），没有 `<root><slot>` 包装。
- `.ctb` `node.txt`：富文本节点为 `<?xml version="1.0" encoding="UTF-8"?>\n<node><rich_text …>…</rich_text>…</node>`；纯文本节点为裸文本（无 XML 包装）。
- 解析输入接受四种形态（任务卡契约）：整份 `node.txt` 文档、`<node>…</node>`、`<root>…</root>`、单个（或多个并列）`<rich_text>` 片段；解析器按顶层元素名识别包装，忽略外部包装，只收集全部 `rich_text` 文本槽。

### 1.2 文本槽元素 `<rich_text>`

- 元素文本为槽的纯文本内容（含 XML 实体解码后的 `\n`、空白、Unicode scalar）；元素自身属性即槽样式，属性名与取值 token 见 §2。
- 一个槽内文本不再嵌套子元素（上游约定；`_add_rich_text_from_xml` 只取 `get_child_text()`，`ct_storage_xml.cc:698–715`）。

### 1.3 非文本槽元素 [S]

`get_text_buffer_one_slot_from_xml` 识别的槽元素名（`ct_storage_xml.cc:563–568`）：

| 元素名 | 类别 | T1.4 处理 |
| --- | --- | --- |
| `rich_text` | 文本槽 | 收集为 `TextSpan` 文本 |
| `encoded_png` | 图片/锚点/LaTeX/嵌入文件 | 忽略，不采集其文本与 blob（T1.3/T1.7） |
| `table` | 表格锚点 | 忽略，不采集其内部 `<row><cell>` 文本 |
| `codebox` | 代码框锚点 | 忽略，不采集其内部文本 |

未知元素名作为**透明包装**处理：继续遍历其内部子元素，内部的 `rich_text` 照常收集；不因其出现而报错。整体跳过的只有已知非文本槽元素 `codebox`/`table`/`encoded_png`，以及表格内部 `row`/`cell`、锚定对象（`grid`/`image` 类）与嵌套 `<node>` 子树（实现侧 `markup.rs` 的 `SKIP_NAMES` 集合 + 根 `node` 豁免）。

### 1.4 槽序列、换行与空槽

- 槽按文档顺序排列；换行以字面量 `\n` 出现在槽文本中（不是独立元素）。
- 空槽（文本 `""`）在解析阶段跳过（§5.1）；上游 XML 中空槽可能携带 `justification="left"`（[T] 见 §8 node5），解析时空槽不产生 `Block`/`TextSpan`，其 `justification` 不参与块对齐判定。
- 空内容节点（无任何文本槽）规范化为 `NodeContent::default()`（`blocks` 为空）。

---

## 2. token 全表 [S][H]

### 2.1 `TAG_PROPERTIES` 12 属性（精确顺序）

`ct_const.h:238–250`，`TAG_PROPERTIES` 数组顺序（`ct_format::TAG_PROPERTIES: [&str; 12]` 必须与之一致）：

| # | 属性 token | `ct_const.h` 定义行 | 上游前缀（tag 名） | 类别 | 规格归属 |
| --- | --- | --- | --- | --- | --- |
| 1 | `weight` | 136 | `weight_` | 枚举 | §5.4 |
| 2 | `foreground` | 138 | `foreground_` | 自由型（原色串） | §5.4 |
| 3 | `background` | 140 | `background_` | 自由型（原色串） | §5.4 |
| 4 | `style` | 142 | `style_` | 枚举 | §5.4 |
| 5 | `underline` | 144 | `underline_` | 枚举 | §5.4 |
| 6 | `strikethrough` | 146 | `strikethrough_` | 布尔型 | §5.4 |
| 7 | `scale` | 150 | `scale_` | 枚举 | §5.4 |
| 8 | `invisible` | 152 | `invisible_` | 布尔型（接受 h1..h6） | §5.4 |
| 9 | `family` | 154 | `family_` | 枚举 | §5.4 |
| 10 | `justification` | 156 | `justification_` | 枚举（块级） | §5.3 |
| 11 | `link` | 158 | `link_` | 自由型（结构化见 §7） | §7 |
| 12 | `indent` | 148 | `indent_` | 自由型（非负十进制 u32） | §5.4 |

> 注：上游头文件中 `TAG_INDENT` 定义行号 148 位于 `TAG_SCALE`(150) 之前，但 `TAG_PROPERTIES` 数组内 `indent` 位于末位；数组顺序以上表为准。

### 2.2 属性取值 token 与语义

取值常量定义于 `ct_const.h:163–180`；值语义判定来自 `get_text_tag_name_exist_or_create`（`ct_main_win_buffer.cc:240–385`）。

| 属性 | 合法 token（`token_table()` 列出的枚举值） | 解析语义（未知值宽容降级，§5.4） | 上游证据 |
| --- | --- | --- | --- |
| `weight` | `heavy` | `weight="heavy"` → `Some(Weight::Heavy)`；其余/缺省 → `None`（normal） | `ct_const.h:163`；`ct_main_win_buffer.cc:247–250` |
| `foreground` | （自由型，`values = []`） | 非空原样字符串保留，不解析、不 trim；空/缺省 → `None` | `ct_main_win_buffer.cc:251–253`（直接作为 Pango color 串）；12 位色样例 `#ffff00000000` [T] |
| `background` | （自由型，`values = []`） | 同上，原样保留；样例 `#e6e6e6e6fafa` [T] | `ct_main_win_buffer.cc:254–256` |
| `style` | `italic` | `style="italic"` → `italic = true`；其余/缺省 → `false` | `ct_const.h:164`；`ct_main_win_buffer.cc:292–295` |
| `underline` | `single` | `underline="single"` → `underline = true`；其余（含上游未承载的 `double` 等）→ `false` | `ct_const.h:166`；`ct_main_win_buffer.cc:296–299` |
| `strikethrough` | `true` | `true`/`1`（大小写不敏感）→ `true`；其余 → `false` | `ct_const.h:168`；`ct_main_win_buffer.cc:318–321` |
| `scale` | `h1` `h2` `h3` `h4` `h5` `h6` `small` `sup` `sub` | 逐字匹配 `TextScale::parse`；缺省/未知 → `None`（normal） | `ct_const.h:167,169–176`；`ct_main_win_buffer.cc:257–285` |
| `invisible` | `true`（解析额外接受 `h1`..`h6`） | `true`/`1`（大小写不敏感）或 `h1`..`h6` → `true`；其余 → `false` | `ct_main_win_buffer.cc:286–288`（任意值置 invisible）；`ct_image.cc:337–346`（折叠标题用 `invisible="h1".."h6"`） |
| `family` | `monospace` | `family="monospace"` → `Some(FontFamily::Monospace)`；其余/缺省 → `None` | `ct_const.h:165`；`ct_main_win_buffer.cc:309–317` |
| `justification` | `left` `center` `right` `fill` | 块级，规则见 §5.3；未知值/缺省 → `None`（视同 left） | `ct_const.h:177–180`；`ct_main_win_buffer.cc:270–291`；对齐数组 `TAG_ALIGNMENTS` 顺序 left/right/center/fill（`ct_const.h:253–257`） |
| `link` | （自由型，`values = []`） | 非空原样串保留；结构化解析规则见 §7 | `ct_main_win_buffer.cc:322–336` |
| `indent` | （自由型，`values = []`） | 可选 `+` 前缀的非负十进制 `u32`；负/溢出/非法/缺省 → `None` | `ct_main_win_buffer.cc:243–246`（`max(0, stoi_or_default)`） |

### 2.3 link 四类前缀 [S]

`ct_const.h:42–45`：`webs`、`file`、`fold`、`node`（上游声明顺序；`ct_format::LINK_TYPES = ["webs","node","fold","file"]` 按任务卡顺序，两者均为字符串数组，语义按前缀名匹配，顺序不影响判定）。

| 前缀 | 含义 | 负载形态（原始串） | 证据 |
| --- | --- | --- | --- |
| `webs` | 外部 URL / mailto | `webs <url>`；URL 内控制字符在解析时剥离（§7.2） | `ct_const.h:42`；`ct_misc_utils.cc:371–383` |
| `file` | 本地文件路径 | `file <standard-base64>`，负载为路径字节 | `ct_const.h:43`；`ct_misc_utils.cc:384–386` |
| `fold` | 本地文件夹路径 | `fold <standard-base64>`，负载为路径字节 | `ct_const.h:44`；`ct_misc_utils.cc:387–389` |
| `node` | 文档内节点（可带锚点） | `node <node_id> [anchor]`；anchor 可含空格 | `ct_const.h:45`；`ct_misc_utils.cc:390–397` |

### 2.4 `CtDocumentBuilder` 动作 → storage 属性 token 映射表 [S]

`ct_parser.cc` 中 builder 动作与所写属性一一对应（`add_text`/`close_current_tag`/`add_newline` 为文本/槽动作，不写属性）：

| Builder 动作 | 位置 | 写出的属性 token | 备注 |
| --- | --- | --- | --- |
| `add_weight_tag(level, data)` | `ct_parser.cc:118–125` | `weight="<level>"`；上游导入路径只传 `heavy`（`ct_parser_md.cc:67,80,84`） | 自由传值，规范化只识别 `heavy` |
| `add_italic_tag(data)` | `ct_parser.cc:196–202` | `style="italic"` | — |
| `add_scale_tag(level, data)` | `ct_parser.cc:203–210` | `scale="h<level>"`（level 1..6） | 标题级；`sup`/`sub` 由专用动作 |
| `add_superscript_tag(text)` | `ct_parser.cc:67–73` | `scale="sup"` | — |
| `add_subscript_tag(text)` | `ct_parser.cc:74–80` | `scale="sub"` | — |
| `add_strikethrough_tag(data)` | `ct_parser.cc:138–143` | `strikethrough="true"` | — |
| `add_monospace_tag(text)` | `ct_parser.cc:126–131` | `family="monospace"` | — |
| `add_link(text)` | `ct_parser.cc:132–137` | `link="<get_internal_link_from_http_url(text)>"` | 先经 `CtStrUtil::get_internal_link_from_http_url` 转前缀形态（`ct_misc_utils.cc:1317–1322`） |
| `add_tag_data(tag, data)` | `ct_parser.cc:211–216` | 携带 tag 名文本；不直接产生新属性 | 与 `add_text` 配合开关 `_open_tags` |
| `add_text(text, close_tag)` | `ct_parser.cc:144–159` | 仅累积文本；空文本不推进 offset | — |
| `add_newline()` | `ct_parser.cc:190–195` | 写入 `\n`；无开放标签时不开新槽 | — |
| `close_current_tag()` | `ct_parser.cc:181–189` | 非空槽闭合，开新 `rich_text` 元素并复位开放标签 | — |
| `add_image/add_codebox/add_table` | `ct_parser.cc:51–57,81–89,219–226` | 非文本锚点元素，不产生 `rich_text` 属性 | 归 T1.3/T1.7 |

`get_internal_link_from_http_url`（`ct_misc_utils.cc:1317–1322`）：已是 URL/mailto 形态 → `webs <原串>`；`file://` 前缀 → `file <base64>`；其余 → `webs http://<原串>`。该 http 补全属于导入/UI 侧行为，T1.4 的 `LinkTarget::to_raw` 不做补全（§7.5）。

### 2.5 其他上游常量 [S]

- `WEB_LINK_STARTERS`：`http://`、`https://`、`www.`、`ftp://`（`ct_const.h:229–233`），用于自动识别链接文本（`ct_actions_format.cc:392`、`ct_imports.cc:151`、`ct_text_view.cc:1153`），不参与 storage markup 解析。
- `URL_INVALID_CHARS`：`空格 \n \r \t " < > \ ^ ` { }`（`ct_const.h:236`），用于链接文本切分边界，不是属性 token。

---

## 3. 上游序列化 / 反序列化链 [S]

### 3.1 读槽链（XML → GTK buffer）

1. `get_text_buffer_one_slot_from_xml`（`ct_storage_xml.cc:557–598`）按元素名分流到文本槽或锚点对象（§1.3）。
2. `_add_rich_text_from_xml`（`ct_storage_xml.cc:698–715`）：
   - 取元素唯一子文本节点；文本为空直接返回（空槽不插入）。
   - 遍历元素属性，仅当属性名属于 `TAG_PROPERTIES`（`CtStrUtil::contains`）时保留；其余属性忽略。
   - 属性名+属性值经 `get_text_tag_name_exist_or_create` 生成 GTK tag；有 tag 时 `insert_with_tags_by_name`，否则裸 `insert`。
3. 读回不校验属性值合法性：未识别的值在 GUI 侧 `identified = false` 但 tag 仍加入表（`ct_main_win_buffer.cc:380–383`）；规范化 IR 按 §5.4 宽容降级。

### 3.2 写槽链（GTK buffer → XML）

1. `save_buffer_no_widgets_to_xml`（`ct_storage_xml.cc:669–696`）对每个被序列化区间生成 `<rich_text>` 元素；遍历当前属性 map，**值为空的属性不写出**（`if (not map_iter.second.empty())`）；槽文本来自迭代器区间文本，`change_case` 可做大小写转换（T1.4 不涉及）。
2. `CtTextIterUtil::generic_process_slot`（`ct_misc_utils.cc:802–870`）扫描 buffer：
   - 在**样式属性发生切换**（`rich_text_attributes_update` 报告 delta）或（`list_info` 模式下）换行处断开当前槽，调用序列化回调；
   - 槽断开后把 delta 属性并入当前属性集合。
3. `rich_text_attributes_update`（`ct_misc_utils.cc:740–800`）依据 tag 前缀反推属性：tag 名 `property_value` 形式，前缀（`weight_`/`foreground_`/…）映射回 `TAG_PROPERTIES`；toggle-off 时对应属性清空，toggle-on 时取 tag 名前缀之后的串。
4. 属性 map 类型为 `std::unordered_map<std::string_view, std::string>`（`ct_types.h:77`），因此上游落盘属性顺序由哈希迭代决定，**不是** `TAG_PROPERTIES` 顺序（[T] 样例：`justification` 出现在 `weight` 前、`indent` 出现在 `scale` 前，见 §8.2）。T1.4 的规范化渲染固定按 `TAG_PROPERTIES` 顺序输出（§6.3），解析侧对属性顺序不敏感。

### 3.3 断槽条件（上游行为）

- 样式切换（任一属性 toggled on/off）必断槽。
- 换行：上游 GTK buffer 中段落 tag 在换行边界 toggle；写链在样式 delta 时断槽；空边界上产生的空槽可被持久化（[T] node5 空槽样例）。
- T1.4 解析侧不重算 GTK 断槽：直接以 XML 槽为输入单元，按 §5.1 规则拆分/合并 IR。

---

## 4. 输入解析 token schema 清单（T3.5 边界）[S]

> **边界声明**：本章仅归档上游导入器用于把外部文本（Markdown / HTML / 纯文本）转成 builder 动作的 token schema。**这些导入语法不由本任务实现**；解析器只消费 storage markup（§1–§3）。导入器实现归 T3.5（`ct-import`，`REIMPLEMENTATION_PLAN.md` §10.4）。

### 4.1 Markdown（`ct_parser_md.cc`）

`CtMDParser::_token_schemas()`（`ct_parser_md.cc:36–197`），schema 字段：`open_tag`、`close_tag`、`is_symmetrical`、`has_closetag`、`capture_all`、`action`（schema 定义见 `ct_parser.h:137–150`）。

| 开 token | 闭 token | 对称性/捕获 | builder 动作 → storage token | 行号 |
| --- | --- | --- | --- | --- |
| `__` | `__` | 对称 | `add_weight_tag("heavy", data)` → `weight="heavy"` | 66 |
| `_` | `_` | 对称 | `add_italic_tag` → `style="italic"` | 70 |
| `*` | `*` | 对称 | `add_italic_tag` → `style="italic"` | 74 |
| `***` | `***` | 对称 | `add_italic_tag` + `add_weight_tag("heavy")` | 79 |
| `**` | `**` | 对称 | `add_weight_tag("heavy", data)` | 83 |
| `[` | `)` | 非对称，捕获内部 | 展示文本 + `add_link(url)` → `link=…` | 87 |
| `` ` `` | `` ` `` | 对称，捕获 | `add_monospace_tag` → `family="monospace"` | 103 |
| `[^` | `]` | 非对称 | 脚注（未实现）：原文回写 | 107 |
| `~~~` / ``` ``` ``` | 同开 token | 对称，捕获 | `add_codebox(lang, text)`（非文本槽） | 112–113 |
| `* ` / `- ` | `\n` | 非对称 | `add_list(level, data)`（纯文本前缀） | 115–117 |
| ` -` / `-` | 空格 / — | 透传 | 无动作（列表透传） | 120–121 |
| `~~` | `~~` | 对称 | `add_strikethrough_tag` → `strikethrough="true"` | 123 |
| `` `` `` | `` `` `` | 对称 | 原文回写（反引号透传） | 126 |
| `# ` | `\n` | 非对称 | `add_scale_tag(1, …)` → `scale="h1"` | 129 |
| `## ` | `\n` | 非对称 | `add_scale_tag(2, …)` → `scale="h2"` | 134 |
| `### `…`###### ` | `\n` | 非对称 | `add_h3` → `scale="h3"` | 139–142 |
| `\n==` | `\n` | 非对称 | 上一段文本补 h1 | 145 |
| `\n----` | `\n` | 非对称 | 上一段文本补 h2 | 150 |
| `***\n` | 空格 | 非对称 | `add_hrule`（水平线文本） | 156 |
| `|` | `\n` | 非对称 | 表格单元格（非文本槽） | 161 |
| `| -` | `- |\n` | 非对称 | 表头分隔（忽略） | 166 |
| `![` | `)` | 非对称，捕获 | `add_image(uri)`（非文本槽） | 171 |
| `<` | `>` | 非对称 | 原文文本 + `add_link` → `link=…` | 186 |

### 4.2 HTML（`ct_parser_html.cc`）

HTML 路径不走 `CtTextParser` token_schema，而是 SAX 式 `handle_starttag`（`ct_parser_html.cc:250–377`，基类 `ct_parser.h:301–316`）：

| HTML 标签/属性 | 映射的 builder 动作 → storage token | 行号 |
| --- | --- | --- |
| `strong` / `b` | `weight="heavy"` | 274–275 |
| `i` / `em` | `style="italic"` | 276–277 |
| `u` | `underline="single"` | 278 |
| `s` | `strikethrough="true"` | 279 |
| `code` | `family="monospace"`（可附 `style` 解析） | 375–377 |
| `a[href]` | `add_link` 经 `get_internal_link_from_http_url` → `link=…` | 330–334 |
| `sup` / `sub` | `scale="sup"` / `scale="sub"` | 316–318 |
| `h1`…`h6` | `scale="<tag>"`（前置换行） | 319–325 |
| `p`/`div`/`blockquote`/`hr` 的 `align`、`span`/`font` 的 `color`/`style` | `justification` / `foreground` / 样式属性 | 283–311 |
| `br` | 换行 | 336–338 |
| `ol`/`ul`/`li`、`img`、`pre`、`table` | 列表/图片/空白保持/表格（非文本槽） | 339–374 |

### 4.3 纯文本（`ct_parser_text.cc`）

- `ct_parser_text.cc` 提供 `CtTextParser` 基类（token 分桶、`parse_tokens`、`tokenize`，75–234 行）与 `CtTokenMatcher`（270 行起），**纯文本导入本身不登记任何格式化 schema**：全部字符按裸文本落入 `add_text`，无 storage 属性。
- 其余导入器（Tomboy/Zim/KeepNote/Mempad/IndentedList/Treepad/Leo/RedNotebook/NoteCase，见 `ct_parser.h:460–560`）同样归 T3.5。

---

## 5. 规范化 IR 规则 [H][S][T]

输入：单个节点的 storage markup（§1）；输出：`ct_core::NodeContent { blocks, anchors: vec![] }`。规范化规则与 T1.3 §4.4 的投影口径兼容（增量规则，不破坏纯文本拼接）。

### 5.1 槽扫描与空槽跳过

1. 单遍按文档顺序遍历节点元素；收集全部 `rich_text` 文本槽。已知非文本槽元素 `codebox`/`table`/`encoded_png` 整体跳过（其内部 `row`/`cell`、锚定对象与嵌套 `<node>` 子树一并跳过）；**未知元素名按透明包装处理**，继续向下遍历，其内部 `rich_text` 照常收集。非文本槽内部文本不进入 `plain_text()`。
2. 槽文本为空 `""` → 跳过：不产生 `Block`/`TextSpan`，不推进文本字符数，其 `justification`/`link` 等属性不参与任何判定。
3. 非空槽文本按 `\n` 做 **inclusive** 拆分（等价 `split_inclusive('\n')`）：每个片段成为当前 `Block` 的一个文本贡献；片段末尾的 `\n` 保留在片段文本中。
4. 片段以 `\n` 结尾 → 关闭当前 `Block`；下一片段从新的空 `Block` 开始。上一槽文本若无换行结尾，文本接续到当前 `Block`。

### 5.2 Block 生成

- 每个被关闭（或扫描结束时尚未关闭）的 `Block` 至少含一个 `TextSpan`；拆分后无文本片段的空 `Block` 不落盘。
- `Block.justification` 由 §5.3 规则确定；`Block.spans` 顺序保持文档顺序。
- 解析结果 `anchors` 固定为空 `Vec`；锚定对象归 T1.3/T1.7。

### 5.3 块级 justification 规则

- 维护当前 open `Block` 的 `justification: Option<Justification>`，初值 `None`。
- 对槽拆分出的每个片段：若当前块 `justification` 仍为 `None`，且该槽带**显式合法** `justification` 属性，则立即采用：`left` → `Some(Left)`、`center` → `Some(Center)`、`right` → `Some(Right)`、`fill` → `Some(Fill)`。
- 块一旦确定为 `Some(...)`，后续槽不再覆盖；槽无显式值时块维持现状。片段以 `\n` 结尾关闭块后，下一块以 `None` 重新开始，可再由所在槽的显式 justification 赋值。
- 未知 justification 值、缺失、空串 → 不赋值（`None`），视同上游默认 left。
- 口径说明：这是上游 GTK 段落 tag 语义的块级近似；同一块内局部槽的 justification 变化不被表达（与 T1.3 §4.4 同口径）。

### 5.4 `SpanStyle` 属性映射表

属性值为空串视为未设置；属性名未知 → 忽略；属性值未知 → 按缺省（宽容解析，与 T1.3 §4.4 一致），合法 token 语义不降级。

| `SpanStyle` 字段 | 上游属性 | 映射规则 | 缺省 |
| --- | --- | --- | --- |
| `weight: Option<Weight>` | `weight` | `heavy` → `Some(Heavy)`；其余 → `None` | `None` |
| `italic: bool` | `style` | `italic` → `true`；其余 → `false` | `false` |
| `underline: bool` | `underline` | `single` → `true`；其余（含 `double`）→ `false` | `false` |
| `strikethrough: bool` | `strikethrough` | `true`/`1`（大小写不敏感）→ `true`；其余 → `false` | `false` |
| `invisible: bool` | `invisible` | `true`/`1`（大小写不敏感）→ `true`；`h1`..`h6` → `true`；其余 → `false` | `false` |
| `scale: Option<TextScale>` | `scale` | `TextScale::parse(value)`（`h1..h6/small/sup/sub`）；未知/缺省 → `None` | `None` |
| `indent: Option<u32>` | `indent` | 可选前导 `+`，非负十进制整数；`u32::try_from` 成功 → `Some(n)`；负值/溢出/非法/缺省 → `None` | `None` |
| `family: Option<FontFamily>` | `family` | `FontFamily::parse(value)`（仅 `monospace`）；未知/缺省 → `None` | `None` |
| `foreground: Option<String>` | `foreground` | 非空原样字符串（不解析、不 trim）；空/缺省 → `None` | `None` |
| `background: Option<String>` | `background` | 同上，原样保留 | `None` |
| `link: Option<String>` | `link` | 非空原样字符串（不做结构化解析；结构化类型由 `LinkTarget::parse` 按需派生）；空/缺省 → `None` | `None` |

- 每个非空文本片段生成一个 `TextSpan { text: 片段原文, style }` 追加到当前块。
- 布尔大小写不敏感判定适用于 ASCII 形式的 `true`/`1`；`1` 为真的规则来自 T1.3 §4.4 口径（上游 GUI 侧只识别精确 `true`，见 §9.3）。

### 5.5 规范化合并

- 同一 `Block` 内：相邻两个 `TextSpan` 的 `SpanStyle` 完全相等（`PartialEq`）时，文本拼接为一个 span；跨 `Block` 不合并。
- 合并只影响 span 边界，不改变 `plain_text()` 与字符偏移语义；合并后 span 文本保持原顺序拼接。

### 5.6 解析错误

- XML 语法错误（未闭合标签、非法实体、 malformed 元素等）→ `FormatError::Xml(String)`（`thiserror`，`Display + Error`），不 panic。
- 未知属性名、未知属性值不报错，宽容降级；未知元素名按 §5.1 透明包装遍历（已知非文本槽元素整体跳过），不报错。
- 非 UTF-8 输入按 T1.3 边界拒绝（`InvalidUtf8` 由存储层处理，不在本解析器内恢复编码）。

### 5.7 公开 API 契约（与任务卡逐条一致）

```rust
// ct-format
pub fn parse_node_markup(xml: &str) -> Result<ct_core::NodeContent, FormatError>;
pub fn render_node_markup(content: &ct_core::NodeContent) -> String;

pub const TAG_PROPERTIES: [&str; 12]; // 顺序见 §2.1
pub struct TokenDef { pub property: &'static str, pub values: &'static [&'static str] }
pub fn token_table() -> &'static [TokenDef];
pub const LINK_TYPES: [&str; 4];     // ["webs","node","fold","file"]
```

- `token_table()` 枚举型属性列出 §2.2 的合法值；自由型 `foreground`/`background`/`indent`/`link` 的 `values` 为空，格式由 §2.2/§5.4/§7 说明。
- `FormatError` 位于 `ct-format::error.rs`；`parse` 接受 §1.1 的四种输入形态。

---

## 6. 规范化渲染 `render_node_markup` [H][S]

### 6.1 输出格式

- 非空 `NodeContent`：

```
<?xml version="1.0" encoding="UTF-8"?>
<node><rich_text attr="…">…文本…</rich_text>…</node>
```

- 空 `NodeContent`（`blocks` 为空）：输出带 XML 声明的 `<?xml version="1.0" encoding="UTF-8"?>\n<node></node>`（不带 `<root><slot>` 包装）。
- 不输出锚定对象元素（`codebox`/`table`/`encoded_png`）；它们由 T2.x 写路径在存储层装配。

### 6.2 槽与块

- 按 `blocks` 顺序逐块、块内按 `spans` 顺序输出 `<rich_text>` 槽；span 文本原样写入。
- 文本中的换行以字面量 `\n` 保留在槽内；不额外插入换行或空白。

### 6.3 属性写出规则

- 属性顺序严格按 `TAG_PROPERTIES`（§2.1）；仅写出非缺省项。
- `SpanStyle` 各字段到属性 token 的反向映射（与 §5.4 一一对应）：

| 字段非缺省 | 写出属性 | 取值 |
| --- | --- | --- |
| `Some(Heavy)` | `weight="heavy"` | — |
| `true`（italic） | `style="italic"` | — |
| `true`（underline） | `underline="single"` | — |
| `true`（strikethrough） | `strikethrough="true"` | — |
| `true`（invisible） | `invisible="true"` | 不写出 `h1..h6`（信息损失见 §9.1） |
| `Some(scale)` | `scale="<as_str>"` | `TextScale::as_str()` |
| `Some(indent)` | `indent="<n>"` | 十进制，不带 `+` |
| `Some(Monospace)` | `family="monospace"` | — |
| `Some(foreground)` | `foreground="<原值>"` | 原样串 |
| `Some(background)` | `background="<原值>"` | 原样串 |
| `Some(link)` | `link="<原始串>"` | 原样串；不做结构化重编码（§7.5） |

- **justification 重复写出**：`Block.justification == Some(j)` 时，该块的**每个 span 槽**都写 `justification="<j>"`，包含 `Some(Left)`；`None` 时不写出该属性。

### 6.4 XML 转义规则

- 文本节点：`&` → `&amp;`，`<` → `&lt;`，`>` → `&gt;`（与上游 `add_child_text` 行为一致；[T] fixtures 中可见 `&lt;`/`&gt;`/`&amp;`）。
- 属性值：`&` → `&amp;`、`<` → `&lt;`、`>` → `&gt;`、`"` → `&quot;`；控制字符 `\n` → `&#10;`、`\r` → `&#13;`、`\t` → `&#9;`；其余字符原样（UTF-8 不转义为实体）。
- 不在文本中编码 `\n`、空白与非 ASCII Unicode。

### 6.5 往返律

1. 解析往返：`parse(render(parse(xml))) == parse(xml)`（IR 相等；含 blocks/spans/SpanStyle/justification）。
2. 渲染往返：`render(parse(render(IR))) == render(IR)`（序列化字符串相等）。
3. 文本保真：每个节点 `parse_node_markup(...).plain_text()` 与源 XML 槽文本流**逐字节/逐字符一致**（含换行、空白、Unicode）；fixture 约束见 §8。

---

## 7 `LinkTarget` 结构化解析规则 [S][H]

### 7.1 类型与 API

```rust
pub enum LinkTarget {
    Webs { url: String },
    Node { node_id: i64, anchor: Option<String> },
    File { path: Vec<u8> },
    Fold { path: Vec<u8> },
    Unknown(String),
}
impl LinkTarget {
    pub fn parse(raw: &str) -> Self;
    pub fn to_raw(&self) -> String;
}
```

- 解析失败一律退化为 `Unknown(raw)`，不 panic；`Unknown` 保留原始串。

### 7.2 `parse(raw)` 规则

以单个空格 `" "` 切分原始串（上游 `g_strsplit` 语义，`ct_misc_utils.cc:367–397`）：

| 前缀（首段） | 规则 | 失败退化 |
| --- | --- | --- |
| `webs` | `Webs { url }`：按单空格切分，url = 前缀后**第二段**（到下一个空格为止的 token）；再剥离码点 `< 0x20` 的控制字符（`\n`、`\r`、`\t`、NUL 等；`0x7F` 保留）。与上游 `get_link_entry_from_property`（`ct_misc_utils.cc:367–405`）一致，URL 内空格会被截断 | 缺负载或剥离后为空 → `Unknown(raw)` |
| `node` | 第二段为有符号十进制 `i64`（`std::stol` 语义）；若存在第三段及之后，anchor = 第二个空格之后的完整子串（**可含空格**）；否则 `anchor = None` | id 缺失/非法/溢出 → `Unknown(raw)` |
| `file` | 第二段先剥离 ASCII 空白，再按标准字母表严格 base64 解码为路径字节 `Vec<u8>` | base64 非法/解码为空/缺负载 → `Unknown(raw)` |
| `fold` | 同上，解码为 `Fold.path` | 同上 |
| 其他前缀 / 空串 / 缺负载 | `Unknown(raw)` | — |

- base64（file/fold）：**先剥离全部 ASCII 空白**（空格、`\t`、`\r`、`\n` 等），再按标准字母表严格解码；不做 URL-safe 兼容、不自动补 `=`。解码失败或解码结果为空 → `Unknown(raw)`（与 T1.3 §4.4 的 base64 口径一致）。
- webs 控制字符剥离的上游动机：XML 实体 `&#10;` 引入的换行导致部分 Cairo 版本 PDF 生成失败（`ct_misc_utils.cc:373–381` 注释）。
- 锚点可含 Unicode（[T] `node 5 йцукенгшщз`，anchor = `йцукенгшщз`）。

### 7.3 `to_raw` 规则

| 变体 | 原始串 |
| --- | --- |
| `Webs { url }` | `webs <url>` |
| `Node { node_id, anchor }` | `node <十进制 id>`；anchor 非空时追加 ` <anchor>` |
| `File { path }` | `file <standard-base64(path)>` |
| `Fold { path }` | `fold <standard-base64(path)>` |
| `Unknown(raw)` | `raw` 原样 |

### 7.4 与上游回写函数的差异（明确归 UI 层）

- 上游 `get_link_property_from_entry`（`ct_misc_utils.cc:411–440`）对 `webs`：若 URL 不以 `mailto:`/`scheme://` 开头（`startswith_url`，`ct_misc_utils.cc:673`），会前置 `http://`。**`to_raw` 不做该补全**：补全属于编辑器/UI 层动作，规范化往返层保持原始形态。
- 上游 `get_internal_link_from_http_url`（`ct_misc_utils.cc:1317–1322`）在导入路径把非 URL 串补 `http://`、把 `file://` 转 base64；该转换归 T3.5 导入器，不归 `LinkTarget`。
- 上游 `std::stol` 对非法 id 抛异常；本实现按 `Unknown(raw)` 处理（不 panic）。

### 7.5 原始串保留

`SpanStyle.link` 仍保存上游原始属性串；`LinkTarget` 是按需派生的结构化视图。`render_node_markup` 写出 `link` 时直接使用原始串（§6.3），不对 `Unknown`/结构化结果做重编码。

---

## 8. fixture 实测 [T]

扫描方式：`python3 out/t14_scan.py`（标准库 `xml.etree.ElementTree`，独立于 Rust 实现；脚本位于 gitignored 的 `out/`）。样本：`test_документ.ctd`、`test_pdf_unicode_link.ctd`、`MULTI_NODE_TEST_FIXTURE.ctd`；`.ctb` 用 `python3 sqlite3` 抽样 `node.txt`。

### 8.1 三 fixture token 覆盖矩阵（出现次数 = 携带该属性的 rich_text 槽数）

| 指标 / 属性 | test_документ.ctd | test_pdf_unicode_link.ctd | MULTI_NODE_TEST_FIXTURE.ctd |
| --- | ---: | ---: | ---: |
| `rich_text` 槽总数 | 68 | 7 | 47 |
| 空槽（文本 `""`） | 7 | 0 | 0 |
| `weight` | 1 | 0 | 0 |
| `foreground` | 1 | 0 | 0 |
| `background` | 1 | 0 | 0 |
| `style` | 1 | 0 | 0 |
| `underline` | 1 | 0 | 0 |
| `strikethrough` | 1 | 0 | 0 |
| `scale` | 9 | 0 | 0 |
| `invisible` | 0 | 0 | 0 |
| `family` | 1 | 0 | 0 |
| `justification` | 10 | 0 | 0 |
| `link` | 5 | 4 | 3 |
| `indent` | 4 | 0 | 0 |
| 未知属性名 | 无 | 无 | 无 |

取值分布：

- `test_документ.ctd`：
  - `weight`: `heavy` ×1
  - `foreground`: `#ffff00000000` ×1；`background`: `#e6e6e6e6fafa` ×1
  - `style`: `italic` ×1；`underline`: `single` ×1；`strikethrough`: `true` ×1
  - `scale`: `h1/h2/h3/h4/h5/h6/small/sup/sub` 各 ×1
  - `family`: `monospace` ×1
  - `justification`: `fill` ×1、`center` ×1、`right` ×1、`left` ×7
  - `indent`: `1` ×2、`2` ×2
  - `link`: `webs http://www.ansa.it`、`node 4`、`node 5 йцукенгшщз`、`fold L2V0Yw==`、`file L2V0Yy9mc3RhYg==` 各 ×1（webs 1、node 2、fold 1、file 1）
- `test_pdf_unicode_link.ctd`：`link` ×4（`file` ×3、`fold` ×1），取值见 §8.2 末表。
- `MULTI_NODE_TEST_FIXTURE.ctd`：`link` ×3（全部 `file`：node45 ×1、node46 ×2），取值见 §8.2。

### 8.2 关键节点记录

#### `test_документ.ctd` node2（`unique_id="2"`, name=`b`, `prog_lang="custom-colors"`）

- rich_text 槽 36 个；纯文本 86 字符 / 86 字节；无锚定对象。
- 纯文本（`plain_text()` 期望）：

```
ciao rich\nfore\nback\nbold\nitalic\nunder\nstrike\nh1\nh2\nh3\nh4\nh5\nh6\nsmall\nasuper\nasub\nmono\n
```

- 代表槽：`justification="fill"` / `justification="center" weight="heavy"` / `foreground="#ffff00000000"` / `background="#e6e6e6e6fafa"` / `style="italic"` / `justification="right" underline="single"` / `strikethrough="true"` / `scale="h1"…"h6"` / `scale="small"` / `indent="1" scale="sup"` / `indent="2" scale="sub"` / `family="monospace"`；其余为裸文本槽或纯换行槽。
- 上游落盘属性顺序示例（`.ctb` `node.txt` 抽样，非 `TAG_PROPERTIES` 顺序）：`<rich_text justification="center" weight="heavy">`、`<rich_text indent="1" scale="sup">`；规范化渲染统一按 §2.1 顺序。

#### `test_документ.ctd` node5（`unique_id="5"`, name=`e`, `prog_lang="custom-colors"`）

- rich_text 槽 25 个；纯文本 201 字符 / 209 字节；锚定对象 7 个（codebox 1、table 2、encoded_png 4），解析时全部忽略。
- 纯文本（`plain_text()` 期望）：

```
anchored widgets:\n\ncodebox:\n\n\nanchor:\n\n\ntable:\n \n\nimage:\n\n\nembedded file:\n\n\nlatex equation:\n\n\nlink to web ansa.it\nlink to node ‘d’\nlink to node ‘e’ + anchor\nlink to folder /etc\nlink to file /etc/fstab\n
```

- 7 个空槽携带 `justification="left"`（解析跳过，不产生块）；5 个 link 槽：

| 原始 link 属性 | `LinkTarget::parse` 期望 |
| --- | --- |
| `webs http://www.ansa.it` | `Webs { url: "http://www.ansa.it" }` |
| `node 4` | `Node { node_id: 4, anchor: None }` |
| `node 5 йцукенгшщз` | `Node { node_id: 5, anchor: Some("йцукенгшщз") }` |
| `fold L2V0Yw==` | `Fold { path: b"/etc" }` |
| `file L2V0Yy9mc3RhYg==` | `File { path: b"/etc/fstab" }` |

- 锚点 offset（T1.3 §4.4.1 已记录）：原始 28/39/49/51/61/79/98 → 归一化 28/38/47/48/57/74/92。

#### `MULTI_NODE_TEST_FIXTURE.ctd` node2（`unique_id="2"`, name=`A`）

- rich_text 槽 1 个；纯文本 37 字符 / 37 字节；锚定对象 3 个（codebox、table、encoded_png）。
- 纯文本（`plain_text()` 期望）：`only A\n\nCode box:\n\n\nTable:\n\n\nImage:\n\n`
- 锚点 offset（T1.3 §4.4.1）：原始 18/28/38 → 归一化 18/27/36；原始末值 38 大于文本长度 37，依赖归一化扣除占位。

#### `MULTI_NODE_TEST_FIXTURE.ctd` node45 / node46（file 链接）

- node45（name=`PDF link repro (Windows path)`）：1 条 `file` 链接；node46（name=`PDF link repro (Unicode Windows path)`）：2 条 `file` 链接（中间夹 1 个纯换行槽）。全 fixture 共 3 条 `file` 链接，无 `webs`/`node`/`fold`。

| 节点 | 原始 link 属性 | 解码路径字节 | 槽显示文本 |
| --- | --- | --- | --- |
| node45 | `file RDpcZm9vXGJhciAodGVzdCkudHh0` | `D:\foo\bar (test).txt` | `D:\foo\bar (test).txt` |
| node46 | `file RDpcZm9vXGJhciAocsOpc3Vtw6kpLnR4dA==` | `D:\foo\bar (résumé).txt` | `D:\foo\bar (résumé).txt` |
| node46 | `file QzpcZm9vXGJhciAocsOpc3Vtw6kpLnR4dA==` | `C:\foo\bar (résumé).txt` | `C:\foo\bar (résumé).txt` |

#### `test_pdf_unicode_link.ctd` node1（name=`Unicode file link`）

- rich_text 槽 7 个（4 link 槽 + 3 纯换行槽）；纯文本 87 字符 / 93 字节。
- link base64 解码抽样（`python3 base64.b64decode`）：

| 原始 link 属性 | 解码路径字节 |
| --- | --- |
| `file RDpcZm9vXGJhciAocsOpc3Vtw6kpLnR4dA==` | `D:\foo\bar (résumé).txt` |
| `file QzpcZm9vXGJhciAocsOpc3Vtw6kpLnR4dA==` | `C:\foo\bar (résumé).txt` |
| `file QzpcZm9vXGEjYiZjJ2QlLnR4dA==` | `C:\foo\a#b&c'd%.txt` |
| `fold cmVsYXRpdmVccsOpc3Vtw6kudHh0` | `relative\résumé.txt` |

### 8.3 `.ctb` `node.txt` 抽样

- 纯文本节点（如 node1、node3、node6、node7、node8、node9）：`txt` 为裸文本，无 XML 包装。
- 富文本节点（node2、node4、node5）：`txt` 为 `<?xml version="1.0" encoding="UTF-8"?>\n<node><rich_text …>…</rich_text>…</node>`，与 `.ctd` 富文本子树同格式（T1.4 解析器可直接消费）。
- `.ctb` 各 `codebox/grid/image` 表的 offset 为 GTK buffer offset（含锚点占位），归一化口径归 T1.2/T1.7；T1.4 解析 `node.txt` 富文本时不得把 SQLite raw offset 直接与 `NodeContent.char_len()` 比较（T1.3 §4.4.1 下游约束）。

---

## 9. 下游约束、已知差异与 TODO

### 9.1 core 冻结导致的信息损失（不改 `ct-core`）

- `SpanStyle.invisible` 为 `bool`：上游 `invisible="h1".."h6"` 同时承载「折叠标题层级」信息（`ct_image.cc:337–346`）；IR 只保留真假，`h1..h6` 原值在往返中丢失。待 core 型号版本升级时扩展（不属 T1.4）。
- `SpanStyle.underline` 为 `bool`：仅承载 `single`；上游未在常量中定义 `double` token，double underline 不被 IR 承载（core-model §4.2、ctd-schema §4.4）。

### 9.2 不归本任务的边界

- 锚定对象解析与 offset 归一化：T1.3（`.ctd`）/T1.7（比对 harness）；T1.4 `parse_node_markup` 固定输出 `anchors: vec![]`。
- `.ctb` SQLite 读取与写回：T1.2/T2.1；本任务只处理 `node.txt` 富文本 XML 子树。
- 导入器语法（Markdown/HTML/纯文本及其余 12 类）：T3.5；§4 仅归档 token 清单。
- 写路径装配：T2.x 复用 `render_node_markup` 生成节点富文本子树；codebox/table/image 元素由存储层按 offset 逆变换（XML `char_offset = normalized_offset + k`，T1.3 §4.4.1）装配。
- 多文件 `.ctd` 的 `sha256sum` 引用与外部数据文件：T1.6。
- 编码恢复（非 UTF-8、malformed XML sanitize）：T1.3 边界之外的独立任务（ctd-schema §6.3）。
- 锚点对象的 span 级 canonical 比对：T1.7；当前 compare 口径为扁平 `plain_text`（ctd-schema §5）。

### 9.3 上游行为与本规格的口径差异（已确认，记录备查）

- **属性落盘顺序**：上游 `CtCurrAttributesMap` 为 `unordered_map`（`ct_types.h:77`），落盘顺序由哈希迭代决定；本规格渲染固定按 `TAG_PROPERTIES` 顺序。解析侧顺序不敏感，故不影响往返 IR 等价；仅序列化字符串与上游原件在属性顺序上可能不同。
- **`LINK_TYPES` 数组顺序**：任务卡 API 为 `["webs","node","fold","file"]`；上游 `ct_const.h:42–45` 声明顺序为 `webs/file/fold/node`。数组仅作清单用途，判定按前缀名精确匹配。
- **link 回写不补 `http://`**：上游 `get_link_property_from_entry` 对裸域名补 `http://`；`to_raw` 不补全（§7.4）。
- **webs 负载切分（对齐上游，非差异）**：解析按单空格切分，只取前缀后第二段作为 URL（URL 内空格被截断），再剥离 `<0x20` 控制字符；与上游 `get_link_entry_from_property`（`ct_misc_utils.cc:367–405`）行为一致。
- **file/fold base64（对齐 T1.3 §4.4）**：先剥离全部 ASCII 空白（空格/`\t`/`\r`/`\n` 等），再按标准字母表严格解码；解码失败或结果为空 → `Unknown(raw)`；不做 URL-safe 兼容、不自动补 `=`。
- **strikethrough 合法值**：上游 GUI 侧仅把精确 `"true"` 识别为 strike（`ct_main_win_buffer.cc:318–321`）；本规格按 T1.3 §4.4 口径额外接受大小写不敏感的 `"1"`，未知值仍降级为 `false`。

### 9.4 已知 TODO / 风险点

- `indent` 上游为栈式/边距语义（`INDENT_MARGIN * indentVal`），IR 仅保存层级数值；GUI 边距换算归 T5.x。
- `foreground`/`background` 12 位色（如 `#ffff00000000`）在 IR 中保持原始串；到 24 位 `Rgb24` 的归一化由存储层另做（core-model §3.2）。
- 未覆盖风险：损坏 XML 的容错恢复、超长文本/槽数的资源上限、link 悬空目标（指向不存在的 node_id）的校验——均不在 T1.4 验收范围。

### 9.5 验收命令（任务卡给定，供实现/审查对照）

```bash
export PATH="$HOME/.cargo/bin:$PATH"
cargo test -p ct-format --offline --locked
bash scripts/check.sh
cargo test -p ct-storage ctd_read --offline --locked
cargo run -q -p ct-testkit --offline --locked -- compare --fixture test_документ.ctd
```

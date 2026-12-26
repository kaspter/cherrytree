# Canonical dump 规范（v1.0，T1.7 定稿）

> 状态：**v1.0 finalized（T1.7，2026-12-27）**。本版在 v0.1（T0.5，信封/排序/归一化/exact diff 语义）之上定稿最终 `document` 载荷、anchor offset 归一化、各格式 truth 来源、目录 `source_sha256` 确定性定义与全量 compare 报告 schema。
> 上游基线：`giuspen/cherrytree` `master @ 1d4923ea`；核心模型字段/位域/不变量以 `docs/rust/spec/core-model.md` v1.0 为准；富文本 token 与解析规则以 `docs/rust/spec/richtext-markup.md` v1.0 为准；`.ctd`/`.ctb` 映射口径见 `ctd-schema.md` §4.4/§5 与 `ctb-schema.md` §4/§5。
> 本文件只冻结**投影口径、顺序、归一化与比较语义**，不规定实现代码；B2 按本文件实现 `ct-testkit` 统一投影与 compare harness。

## 0. 范围、证据与边界

- **用途**：给 `.ctb` / `.ctd` / `.ctx` / `.ctz` / 目录多文件提供可重复、可 exact diff 的结构快照，供 L1/L2/L3 验收。
- **证据等级**：[H] 计划与既有规格（core-model / ctd-schema / ctb-schema / crypt-container / richtext-markup / T1.4 handoff）；[S] 上游源码；[T] fixtures 实测（`crates/ct-testkit/fixtures/`，10 个存储 fixtures）。
- **写域**：本 spec 文件。不实现往返/写入（T2.x），不放宽归一化以通过 diff；任何口径调整须写入 `docs/rust/plan/decisions.md` 并经 AH 确认。
- **既有实现现状（定稿核对）**：`crates/ct-testkit/src/lib.rs` 已存在 `CanonicalDump` 信封、`schema_version=1`、`sha256_bytes()`、`sha256_file()`、`list_fixtures()`（相对路径 `/` 分隔、字节序排序、排除隐藏文件与 `README.md`）；**尚未实现**目录型多文件的规范列表哈希（见 §8.2）。`source_sha256` 仅用于 `CanonicalDump` 信封，不进 `CompareReport`（§8.1/§9.1）。

## 1. 信封（envelope）

`ct_testkit::CanonicalDump`：

| 字段 | 类型 | 说明 |
| --- | --- | --- |
| `schema_version` | u32 | 当前固定为 `1`（`CANONICAL_DUMP_SCHEMA_VERSION`） |
| `source_sha256` | string | 源文档原始字节的小写 hex SHA-256；目录型多文件为 §8 的规范列表哈希；单文件口径见 §8.1 |
| `document` | object | 文档载荷，结构见 §2 |

序列化规则（沿用 v0.1，冻结）：UTF-8；`serde_json::to_string_pretty`（两空格缩进）；非 ASCII 字符原样输出，不转义为实体；结尾追加一个换行；字段顺序固定为信封顺序，再按 §2 固定顺序，不随 map 迭代顺序变化。

## 2. `document` 载荷（v1.0 定稿）

```json
{
  "storage_kind": "ctb | ctd | ctx | ctz | multifile",
  "nodes": [
    {
      "node_id": 0,
      "name": "Node 0",
      "txt": "plain_text 拼接文本",
      "syntax": "",
      "tags": "",
      "is_ro": {"raw": 0, "custom_icon_id": 0, "is_readonly": false},
      "is_richtxt": {"raw": 0, "is_bold": false, "is_italic": false, "is_underline": false, "is_strike": false, "foreground_set": false, "foreground_rgb24": 0, "is_rich": false},
      "has_codebox": false,
      "has_table": false,
      "has_image": false,
      "level": {"raw": 0, "exclude_child_from_search": false, "exclude_me_from_search": false},
      "ts_creation": "<TS>",
      "ts_lastsave": "<TS>",
      "blocks": [
        {
          "justification": null,
          "spans": [
            {
              "text": "span 原文",
              "style": {
                "weight": null,
                "italic": false,
                "underline": false,
                "strikethrough": false,
                "scale": null,
                "indent": null,
                "family": null,
                "foreground": null,
                "background": null,
                "invisible": false,
                "link": null
              }
            }
          ]
        }
      ]
    }
  ],
  "codeboxes": [
    {"node_id": 0, "offset": 0, "justification": "left", "txt": "", "syntax": "", "width": 500, "height": 100, "is_width_pix": true, "do_highl_bra": true, "do_show_linenum": false}
  ],
  "grids": [
    {"node_id": 0, "offset": 0, "justification": "left", "txt": "", "col_min": 60, "col_max": 60, "is_light": false}
  ],
  "images": [
    {"node_id": 0, "offset": 0, "justification": "left", "kind": "png", "anchor": "", "state": "none", "filename": "", "link": "", "blob_sha256": "", "blob_len": 0, "time": "<TS>"}
  ],
  "children": [{"node_id": 0, "father_id": 0, "sequence": 1, "master_id": 0}],
  "bookmarks": [{"node_id": 0, "sequence": 1}]
}
```

### 2.1 顶层与 `storage_kind`

- `storage_kind` 取值与 `core-model.md` §6 token 一一对应：`Ctb→"ctb"`、`Ctd→"ctd"`、`Ctx→"ctx"`、`Ctz→"ctz"`、`MultiFile→"multifile"`；大小写敏感。
- 各格式 truth 来源与 kind 标记见 §7。
- 缺失的表/数组（如 `.ctd` 无 bookmark 表、`.ctb` 无 `is_light` 旧 grid）输出空数组或模型缺省值，**不省略字段**；缺省口径见 `ctd-schema.md` §2 兼容矩阵与 `ctb-schema.md` §4.4。

### 2.2 `nodes` 条目

- **范围**：仅非共享节点（镜像 `.ctb` `node` 表不含共享节点行；共享节点只出现在 `children`，其 clone 出的 anchors 不重复计入 `codeboxes/grids/images`，口径同 `ctd-schema.md` §5）。
- 字段口径（与 T1.2/T1.3 既有投影一致，冻结字段名与顺序）：

| 字段 | 类型 | 口径 |
| --- | --- | --- |
| `node_id` | i64 | 节点唯一 id（`NodeId::raw`） |
| `name` | string | 节点标题原值；SQLite NULL → `null`，XML 缺属性/空串 → `""` |
| `txt` | string | **`plain_text()` 拼接文本**：全部 block 的 span 文本按阅读顺序拼接；不含 `<rich_text>` 标记/属性、不含锚点占位字符、不含 XML 实体包装。富文本节点不再保留 `node.txt` 原始 XML 标记文本（替换 T1.2 §4.5 占位） |
| `syntax` | string | 节点语法原值；`.ctd` 缺省 `custom-colors`，`.ctb` 空串保持空串（core-model §7.3） |
| `tags` | string | 标签串原值；SQLite NULL → `null`，XML 缺属性/空串 → `""` |
| `is_ro` | object | `raw`=`is_ro_bits()` 整数值；`custom_icon_id`=`raw >> 1`；`is_readonly`=bit 0 |
| `is_richtxt` | object | `raw`=`is_richtxt_bits()` 整数值；`is_bold` bit1；`is_italic` bit27；`is_underline` bit28；`is_strike` bit29；`foreground_set` bit2；`foreground_rgb24` bits3..26；`is_rich` bit0 |
| `has_codebox` / `has_table` / `has_image` | bool | 由该节点 `NodeContent.anchors` 是否存在对应 `AnchorKind` 判定（core-model §4.1） |
| `level` | object | `raw`=`level_bits()` 整数值；`exclude_child_from_search` bit1；`exclude_me_from_search` bit0 |
| `ts_creation` / `ts_lastsave` | `<TS>` 或 i64 | 归一化规则见 §4.1 |
| `blocks` | array | 见 §2.3；纯文本节点由 `from_plain_text` 生成单个无样式 block；空内容节点 `blocks: []` |

### 2.3 `blocks` / `spans` / `style`（v1.0 新增 span/style 级）

- `blocks` 保持阅读顺序；`spans` 保持块内顺序；相邻同样式 span 的合并按 T1.4 §5.5 规范化规则（不影响 `plain_text()` 与字符偏移语义）。
- `Block.justification`：`null` 表示上游默认 left；显式值取 `"left" | "center" | "right" | "fill"`。块级判定规则同 richtext-markup §5.3（块内首个显式 justification 定块，换行关闭块后复位）。
- `TextSpan.text`：UTF-8 原文，不做 Unicode 归一化、不折叠空白、不转换换行（core-model §4.1）。
- `style` 固定 11 个字段，顺序与取值如下（映射规则以 richtext-markup §5.4 为准）：

| style 字段 | 类型 | 取值 / 缺省 |
| --- | --- | --- |
| `weight` | `null \| "heavy"` | `null`=常规；`"heavy"`=粗体 |
| `italic` | bool | 缺省 `false` |
| `underline` | bool | 缺省 `false`（`double` 未承载，见 §11） |
| `strikethrough` | bool | 缺省 `false` |
| `scale` | `null \| "h1"|"h2"|"h3"|"h4"|"h5"|"h6"|"small"|"sup"|"sub"` | 缺省 `null` |
| `indent` | `null \| u32` | 十进制非负整数；缺省 `null` |
| `family` | `null \| "monospace"` | 缺省 `null` |
| `foreground` | `null \| string` | 原始属性串（保留 12 位色原值，如 `#ffff00000000`）；空/缺省 `null` |
| `background` | `null \| string` | 原始属性串（如 `#e6e6e6e6fafa`）；空/缺省 `null` |
| `invisible` | bool | 缺省 `false` |
| `link` | `null \| string` | 原始属性串（`webs ...` / `node N [anchor]` / `file <b64>` / `fold <b64>`）；空/缺省 `null`；结构化解析归 T1.4 `LinkTarget`，canonical 不展开 |

- `style` 中 `null` 与缺省 `false` 不等价：Option 字段缺省为 `null`，bool 字段缺省为 `false`。

### 2.4 `codeboxes`

| 字段 | 类型 | 口径 |
| --- | --- | --- |
| `node_id` | i64 | 所属节点 |
| `offset` | i64 | 归一化后 char_offset（§5），scalar 字符数 |
| `justification` | `"left"|"center"|"right"|"fill"` | 空/缺失/未知 → `left` |
| `txt` | string | 代码框文本原值 |
| `syntax` | string | `.ctd` 缺省 `plain-text`；`.ctb` 原值 |
| `width` / `height` | i32 | 缺省 `500` / `100`（ctd-schema §2） |
| `is_width_pix` / `do_highl_bra` / `do_show_linenum` | bool | 非 0 / `true` / `1` 为真 |

### 2.5 `grids`（含 `is_light` 口径）

| 字段 | 类型 | 口径 |
| --- | --- | --- |
| `node_id` | i64 | 所属节点 |
| `offset` | i64 | 归一化后 char_offset（§5） |
| `justification` | `"left"|"center"|"right"|"fill"` | 缺省 `left` |
| `txt` | string | 完整 `<table ...>...</table>` XML 原始片段（含 `col_widths`/`is_light`/行列；不重建序列化；ctb-schema §4.3） |
| `col_min` / `col_max` | i32 | `col_max` 缺省 `60`；`col_min` 缺省/非法回退 `col_max` |
| `is_light` | bool | `TableLight` → `true`，`TableHeavy` → `false`；由 `<table>` 开标签 `is_light="1"`/`true` 判定（单/双引号均接受） |

### 2.6 `images`

| 字段 | 类型 | 口径 |
| --- | --- | --- |
| `node_id` | i64 | 所属节点 |
| `offset` | i64 | 归一化后 char_offset（§5） |
| `justification` | `"left"|"center"|"right"|"fill"` | 缺省 `left` |
| `kind` | `"png"|"anchor"|"embfile"|"latex"` | 分类顺序见 core-model §5.2：anchor 非空 → `anchor`；`filename=="__ct_special.tex"` → `latex`；`filename` 非空 → `embfile`；否则 `png` |
| `anchor` | string | 锚点名原值；非 anchor 对象为 `""` |
| `state` | `"collapsed"|"expanded"|"none"` | 仅 `anchor` 有效：header 锚点（`^h[1-6]-\d+$`）`state=="coll"` → `collapsed`；header 但非 coll → `expanded`；非 header → `none` |
| `filename` | string | 原始 `filename`；`latex` 为 `__ct_special.tex`；其余 `""` |
| `link` | string | `png` 保留原始 link；`anchor` 折叠时 `"state:coll"`，否则 `""`；`embfile`/`latex` 为 `""` |
| `blob_sha256` | string | 二进制 blob 的小写 hex SHA-256；空 blob → `""` |
| `blob_len` | u64 | blob 字节数；空 blob → `0` |
| `time` | `<TS>` 或 i64 | 仅 `embfile` 承载；归一化规则见 §4.1 |

- blob 口径：`png`=PNG 字节；`embfile`=文件字节；`latex`=LaTeX 源码 UTF-8 字节；`anchor` 无 blob（`""`, `0`）。base64 解码/空白剥离口径同 ctd-schema §4.4.4；多文件外部 blob 由节点目录 `sha256sum` 读取（T1.6），canonical 投影只看到解析后字节。

### 2.7 `children` / `bookmarks`

- `children`：全部节点（含共享节点）；`node_id`、`father_id`、`sequence`（1-based，父列表位置）、`master_id`：列值 `NULL` → JSON `null`；`0` → `0`；`>0` → 整数原值；旧 3 列 schema 缺列 → `0`。NULL 与 `0` 不等价（见 §4.5，与 T1.2 既有 RawTables 投影一致）。
- `bookmarks`：`node_id`、`sequence`（全局 1-based 递增）；悬空 id 保留，不校验存在性。

### 2.8 缺失/缺省字段输出

- 模型缺省值必须显式序列化：空字符串输出 `""`，缺失数组输出 `[]`，bool 缺省 `false`，Option 缺省 `null`。禁止为对齐一侧 diff 而省略字段。
- 文本/Blob 透传列 SQLite NULL → `null`（§4.5）；XML 缺属性 → `""`；无法按 UTF-8 解码的文本/字节输出 `{"hex": "<hex bytes>"}`（§4.3）。

## 3. 排序规则（确定性）

| 集合 | 排序键（逐级） |
| --- | --- |
| `nodes` | `node_id` 升序 |
| `codeboxes`、`grids`、`images` | `node_id` 升序，其次归一化 `offset` 升序；仍相同按规范化 JSON 字典序（现有 `sort_anchored` 语义） |
| `children` | `father_id` 升序，其次 `sequence` 升序，其次 `node_id` 升序 |
| `bookmarks` | `node_id` 升序，其次 `sequence` 升序 |
| 节点内 `blocks` / `spans` | 保持源阅读顺序，不二次排序 |
| 节点内 anchors | 归一化 `offset ASC`，同 offset 保持源顺序（稳定排序） |

排序必须稳定；相同输入的两次投影 JSON 逐字节相等。

## 4. 归一化规则（diff 前两侧统一执行）

1. **时间戳**：`ts_creation`、`ts_lastsave`、`time` 等整数时间戳替换为字面量 `"<TS>"`；仅显式 `--with-timestamps` 时保留原值（`.ctb` 缺列 → `0`，列存在但为 NULL 保留 JSON `null`；`.ctd` 缺省/非法 → `0`）。
2. **路径**：`/tmp/...` 等临时目录前缀替换为 `"<TMP>"`；其它绝对路径（以 `/` 开头或匹配 Windows 盘符）替换为 `"<ABS>"`；只替换完整路径字段值，不改正文文本。
3. **文本**：UTF-8 解码后比较；不做 NFC/NFD 归一化，不折叠空白，不转换 `\r\n` 与 `\n`。无法按 UTF-8 解码的文本记录为 `{"hex": "<hex bytes>"}`。
4. **二进制块**：PNG / 嵌入文件 / LaTeX 源码不内联 base64，统一表示为 `blob_sha256`（小写 hex）+ `blob_len`（§2.6）。
5. **NULL 与空串**：数据库 NULL 输出 JSON `null`，空字符串输出 `""`，二者不等价；`master_id` NULL 保留 `null`（旧 schema 缺列除外）。NULL 保留适用于原值透传列（文本、`master_id`、blob）；数值解码列（`offset`、位域、整数计数）按各自解码器把 NULL/缺省归为 `0`（见 §5.3），不属于本条 NULL 透传范围。
6. **布尔与位域**：同时输出 `raw` 位域整数与解包字段，避免不同解释器口径漂移；bool 由 `!= 0` / `is_str_true`（`true`/`1`，ASCII 大小写不敏感）判定。

## 5. anchor offset 归一化（关键）

### 5.1 通用事实

`.ctd`/多文件 XML 的 `char_offset` 与 `.ctb` SQLite 各表 `offset` 都是 GTK `TextBuffer` iterator offset：每个此前出现的锚定控件在 buffer 中占 **1 个 widget 占位字符**；而 `NodeContent.char_len()` / blocks / spans 只统计文本 span 的 Unicode scalar 数，不含占位（core-model §4.1、ctd-schema §4.4.1）。归一化只对**投影后的 anchors** 生效，不回改原始存储字节。

### 5.2 记号

对节点 `n`，枚举锚定控件 `E_0, E_1, …, E_{m-1}`：XML 来源（`.ctd`/多文件）按 XML 子元素文档顺序；SQLite 来源（`.ctb`/`.ctx`）把该节点在 `codebox`/`grid`/`image` 三表中的全部锚定行先按**原始 offset ASC 稳定排序**，同 offset 再按 `codebox`→`grid`→`image` 表优先级打破平票（表内保持原行序），枚举序号 `k` 即扣除占位用的 `A_k`。

- `A_k` = 排在 `E_k` 之前的锚定控件数量（`anchor_count`，`A_0 = 0`）；
- `T_k` = `E_k` 之前全部 `rich_text` 文本槽累计的 scalar 字符数（空槽贡献 0）；
- `R_k` = 原始 offset（XML 属性值 / SQLite 列值，见 §5.3）；
- 归一化 offset `O_k = R_k.saturating_sub(A_k)`（非负夹到 0，不报错）。

### 5.3 各来源公式

**XML 来源（`.ctd`、多文件目录 `.node.xml`）**，口径同 ctd-schema §4.4.1：

- `R_k`：`char_offset` 属性解析为非负 i64；缺失/非法/负值 → 上游缺省 buffer `T_k + A_k`；
- `O_k = max(0, R_k - A_k)`；
- 扫描结束后校验 `O_k <= final_text_chars`，否则 loader 报 `InvalidAnchorOffset`（错误中 offset 为归一化值）。

**SQLite 来源（`.ctb`；`.ctx` 内层 `.ctb` 同法）**：

- `.ctb` 的 `node.txt` 富文本子树只含 `rich_text` 槽（实测 fixture 中不含内联 `codebox`/`table`/`encoded_png` 元素）；锚定控件集合 = `codebox` / `grid` / `image` 表中归属该节点的全部行。枚举（扣除占位）顺序：先按**原始 offset ASC 稳定排序**，同 offset 按 `codebox`→`grid`→`image` 表优先级打破平票（对应 ctb-schema §4.3「组间按 codebox→grid→image 追加后对 char_offset 稳定排序」：表优先级只是平票次序，**不是**主排序键）。`A_k` = 该枚举序列中排在 `E_k` 之前的行数（即 `k`，0-based），由 ct-testkit 真值侧从三表独立计数，不由 ct-storage 读取器派生；
- `T_k` = `node.txt` 解析前全部 `rich_text` 槽累计 scalar 字符数；
- `R_k`：`offset` 列整数；NULL/缺列/非法文本 → `0`（数值解码列，沿用 `cell_int` 语义，不归入 §4.5 的 NULL 透传）；
- `O_k = max(0, R_k - A_k)`；
- 归一化前不得把 SQLite raw offset 直接与 `NodeContent.char_len()` 比较（ctb-schema §6.2、ctd-schema §6.2）。

**排序位置**：同一节点内 anchors 按 `O_k ASC` 稳定排序（`sort_by_key` 保序，同 offset 保持源顺序）；`codeboxes/grids/images` 数组层级排序见 §3。

**仅投影后生效**：truth 侧与 loaded 侧各自独立完成上述扣除后再比较；原始 raw offset 不进 dump 语义字段。

### 5.4 实测证据（既有 fixture，ctd-schema §4.4.1）

| fixture / 节点 | 原始 offset（枚举顺序） | prior anchors `k` | 归一化 offset | 文本长度 |
| --- | --- | --- | --- | --- |
| `test_документ.ctd` node5 | 28, 39, 49, 51, 61, 79, 98（XML 文档顺序） | 0,1,2,3,4,5,6 | 28, 38, 47, 48, 57, 74, 92 | 201 |
| `MULTI_NODE_TEST_FIXTURE.ctd` node2 | 18, 28, 38（XML 文档顺序） | 0,1,2 | 18, 27, 36 | 37 |
| `test_документ.ctb` node5 | 28(codebox), 39(image), 49(grid), 51(grid), 61(image), 79(image), 98(image)（三表按 raw offset ASC 合并；同 offset 表优先级 codebox→grid→image） | 0,1,2,3,4,5,6 | 28, 38, 47, 48, 57, 74, 92 | 201 |

逆变换（T2.2 写路径）：第 `k` 个锚定对象写出时 `char_offset = O_k + k`；canonical compare 不涉及。

## 6. 富文本 markup 解析复用边界

- 富文本 span/style IR 统一复用 T1.4 `ct_format::parse_node_markup(xml) -> Result<NodeContent, FormatError>`（richtext-markup §5.7），输出 `blocks/spans` 规范化 IR；`anchors` 固定为空 `Vec`，锚定对象归 §5。
- **复用范围**：两侧仅对**原始 node 子树**做 span/style 解析（`.ctb` 为 `node.txt` 富文本 XML 子树；`.ctd`/多文件为节点内 `rich_text` 槽序列）。
- **truth 侧独立部分**：SQLite 表行、XML 树结构、目录 walker、节点属性、锚点/bookmark、blob 原文字节均由 ct-testkit 独立解析，不调用 `ct-storage` 读取器；标记解析复用 `parse_node_markup` 只是共享确定性归一化，不作为真值来源。
- 解析失败（XML 语法错误、非法实体等）→ `FormatError::Xml`，不 panic；未知属性名/值宽容降级（richtext-markup §5.6）。
- 纯文本节点（`syntax != "custom-colors"`）：`NodeContent::from_plain_text(txt)`，单块无样式 span；空内容 `blocks: []`。

## 7. 各格式 truth 来源与 `storage_kind`

| `storage_kind` | 加载侧（`ct-storage`） | truth 侧（ct-testkit 独立读取，禁用 ct-storage 读取器） |
| --- | --- | --- |
| `ctb` | `ct_storage::ctb::load_ctb(path)` | 只读 SQLite 连接查询独立 6 表（`node/codebox/grid/image/children/bookmark`，RawTables 口径见 ctb-schema §5） |
| `ctd` | `ct_storage::ctd::load_ctd(path)` | 独立 quick-xml 事件/DOM 解析与直接 XML 投影（口径同 ctd-schema §5） |
| `ctx` | `ct_storage::crypt::load_encrypted(path, "7zr")`，内层 `.ctb` | 真值 = `extract_encrypted(path, "7zr").bytes` 解密内层字节的独立 SQLite truth：ct-testkit 用 rusqlite 直接读内层 6 表（不加载模型）；dump 标记 `kind="ctx"`，内层 `ctb` 标记被外层覆盖 |
| `ctz` | `ct_storage::crypt::load_encrypted(path, "7zr")`，内层 `.ctd` | 真值 = 明文 `test_документ.ctd` 的独立 XML truth（`kind="ctz"`；T1.5 记录解出字节与明文 `.ctd` 逐字节相同，无编码差异，crypt-container §6）；`7zr.ctz` 真值 = `extract_encrypted(path, "7zr").bytes` 的独立 XML truth（只解密，不做模型加载） |
| `multifile` | `ct_storage::multifile::load_multifile(path)`（T1.6 冻结接口） | 独立目录 walker：递归读 `subnodes.lst`（CSV int64 顺序）、`bookmarks.lst`（CSV 去重保序）、`<id>/node.xml`；按 `sha256sum` 在节点目录读普通文件 blob；共享节点按 `master_id` clone master 的 `NodeData`/`NodeContent`；畸形 XML 按 T1.6 冻结语义 header-only 兜底：提取 `<cherrytree>`/`<node ...>` 头部，强制 `readonly="1"`，正文替换为 `<rich_text>PARSING ERROR</rich_text>`（`SourCherry`：1 节点 `name="ChatGPT"`、`is_readonly=true`、纯文本 `PARSING ERROR`） |

- 加密 fixture 口令仅测试常量 `"7zr"`，不进生产 API 默认值。
- **`.ctx` 真值取解密内层字节而非明文 `.ctb` 的原因**：T1.5 已记录明文 `test_документ.ctb` 与容器内 `.ctb` 在 `children.master_id` 存在 NULL vs 0 的已知编码差异（crypt-container §6）；按 §2.7/§4.5 的 NULL 保留口径，用明文 raw truth 会与实际容器字节/加载模型不一致，因此 `.ctx` 真值取容器内解密字节的独立 SQLite 投影；明文 `.ctb` 仅作 T1.5 等价性对照，不作为 `.ctx` canonical 真值。
- 共享节点去重口径：`nodes`/`codeboxes`/`grids`/`images` 不含共享 clone 条目；`children` 保留共享行。
- 节点富文本子树之外的表行/XML 树/目录/属性一律独立解析（§6）。

## 8. `source_sha256` 确定性定义

### 8.1 单文件（`.ctb` / `.ctd` / `.ctx` / `.ctz`）

- `source_sha256` = 实际被打开的磁盘字节流的小写 hex SHA-256（流式 64 KiB 分块，复用 `sha256_file` 语义）：`.ctx`/`.ctz` 为**外层容器字节**，不是解密后的内层字节；内层提取字节哈希按 crypt-container §6 单独记录，不进本信封。
- 现有 `sha256_bytes()`（内存字节）与 `sha256_file()`（流式）已实现；`source_sha256` 只属于 `CanonicalDump` 信封，用于源完整性确认。`CompareReport` 字段集合按 §9.1 固定（仅可选 `error` 扩展字段），不强制回填 `source_sha256`，避免与非冻结报告字段冲突。

### 8.2 目录型多文件（`multifile`）——确定性提案（lib.rs 现无实现/占位，B2 按此实现）

> 现状核对：`crates/ct-testkit/src/lib.rs` 只有 `sha256_bytes`/`sha256_file`，**没有**目录列表哈希实现；v0.1 §1 仅留“各文件 `path\0sha256` 规范列表哈希”一句。以下为 v1.0 冻结口径，供 B2 落地为确定性函数。

1. **收集范围**：从目录根递归遍历；仅普通文件（非目录、非符号链接）；隐藏条目（文件名以 `.` 开头）与 `README.md` 排除（与 `list_fixtures()` 一致）；符号链接节点目录/越界路径不纳入哈希。
2. **相对路径**：路径相对目录根，分隔符统一为 `/`（Windows 反斜杠归一为 `/`）；路径必须是合法 UTF-8，非 UTF-8 路径作为比较错误上报，不做 lossy 转换。
3. **排序**：按相对路径字符串的字节字典序升序（Rust `str`/`String` `Ord` 语义），与 `list_fixtures()` 同序。
4. **条目记录**：每条为 `<rel_path>\0<sha256_lowercase_hex>`；其中 `<sha256>` 为该文件全部字节的小写 hex SHA-256。
5. **列表消息**：各条目以 `\n` 连接，**无末尾分隔符**；空目录 → 空消息。
6. **摘要**：`source_sha256` = 对列表消息字节计算 SHA-256 的小写 hex；空消息摘要即 `sha256("") = e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855`。
7. 目录内文件增删、路径改名、字节改动任一发生都会改变列表哈希；目录布局无关文件（隐藏/`README.md`）不参与。

## 9. compare 报告 schema 与退出码

### 9.1 单 fixture 报告 `CompareReport`（既有字段保持兼容）

```json
{
  "fixture": "<调用方传入的名字或路径>",
  "storage_kind": "ctb | ctd | ctx | ctz | multifile",
  "exact": true,
  "difference_count": 0,
  "differences": [
    {"pointer": "/nodes/3/name", "truth": "a", "loaded": "b"}
  ]
}
```

| 字段 | 口径 |
| --- | --- |
| `fixture` | 调用方传入的原始字符串（解析前名字/路径） |
| `storage_kind` | §7 五类 token；加载前无法判定时按扩展名/目录特征标记，错误条目可为 `null` |
| `exact` | 当且仅当两侧 canonical 投影在归一化后逐值精确相等 |
| `difference_count` | `differences` 长度 |
| `differences` | JSON Pointer 差异列表；`pointer` 相对 `document` 载荷根（RFC 6901，`~`→`~0`、`/`→`~1` 转义）；`truth`（独立真值）、`loaded`（ct-storage 投影） |

- 加载/解析错误条目：`exact=false`、`difference_count=0`、`differences=[]`，并可追加可选扩展字段 `error`（错误消息，含节点 id/路径上下文，不含口令/整段原文）。

### 9.2 全量汇总对象（无 `--fixture` 模式）

```json
{
  "schema_version": 1,
  "with_timestamps": false,
  "fixture_count": 10,
  "exact": true,
  "difference_count": 0,
  "fixtures": [CompareReport, "..."]
}
```

- 字段顺序固定：`schema_version` → `with_timestamps` → `fixture_count` → `exact` → `difference_count` → `fixtures`。
- `fixture_count` = 实际发现并尝试比较的 fixtures 数；验收基线为 **10**（`mimetype_ctb.ctb`、`test_документ.ctb`、`test_pdf_unicode_link.ctd`、`MULTI_NODE_TEST_FIXTURE.ctd`、`test_документ.ctd`、`test_документ.ctx`、`test_документ.ctz`、`7zr.ctz`、目录 `test_папка`、目录 `SourCherry`）。
- `exact` = 全部 `fixtures[].exact == true` 且无加载错误；`difference_count` = 各报告 `difference_count` 之和。
- **fixture 发现**：扩展名 `ctb|ctd|ctx|ctz`（ASCII 大小写不敏感）的文件 + 根含 `subnodes.lst` 的目录；排除 `KeepNote`/`ZimWiki` 等导入素材目录；发现顺序按 fixture 相对名字符串字节序排序，保证汇总确定性。
- **退出码**：全部 exact 且无错误 → exit 0；任一 fixture 失败、加载错误或 `exact=false` → exit 非 0。单 fixture 模式仍输出单个 `CompareReport` JSON，`exact=false` 时 exit 非 0。
- 差异顺序：对象键按字典序遍历，数组按下标顺序（现有 `diff_values` 语义），报告数组按 §9.2 发现顺序，整体确定性可复现。

## 10. 负向 diff 示例（B2 单测可对照）

| 场景 | 示例 pointer | `truth` | `loaded` |
| --- | --- | --- | --- |
| 节点标题改动 | `/nodes/0/name` | `"d"` | `"D"` |
| 节点纯文本改动 | `/nodes/0/txt` | `"anchored widgets:\n..."` | `"anchored widgets:"` |
| 少一个节点 | `/nodes` | `9`（长度） | `8` |
| 代码框 offset 偏移 | `/codeboxes/0/offset` | `28` | `29` |
| 表格轻/重表差异 | `/grids/1/is_light` | `true` | `false` |
| blob 被篡改 | `/images/2/blob_sha256` | `<原 hex>` | `<篡改 hex>` |
| blob 长度差异 | `/images/2/blob_len` | `1842` | `0` |
| 图片 kind 误判 | `/images/3/kind` | `"latex"` | `"png"` |
| span 前景色丢失 | `/nodes/1/blocks/0/spans/2/style/foreground` | `"#ffff00000000"` | `null` |
| span 链接丢失 | `/nodes/1/blocks/0/spans/4/style/link` | `"node 5 йцукенгшщз"` | `null` |
| 书签缺失 | `/bookmarks/1/node_id` | `2` | 缺失（`loaded=null`） |
| 共享节点 clone 不一致 | `/nodes/9/blocks/0/spans/0/text` | master 文本 | 空 |

- 人为篡改 blob 字节、删除节点行、改动 offset/样式/链接后，对应 pointer 必须出现差异且 `exact=false`；真值侧独立 walker/解析必须能检出（负向单测口径见 T1.7 任务卡步骤 6）。

## 11. 与 v0.1 的兼容性与扩展点

### 11.1 v0.1 保留不变

信封结构与 `schema_version=1`；§3 排序；`<TS>`/`<TMP>`/`<ABS>` 归一化；UTF-8 不折叠；NULL 与 `""` 不等价；位域 `raw` + 解包字段；exact diff 按 JSON Pointer；fixtures 只读。

### 11.2 v1.0 相对 v0.1 的定稿变更

- `nodes` 新增 `blocks`（§2.3）：span/style 级投影；`nodes[].txt` 仍为 `plain_text()` 拼接文本。
- `grids` 新增 `is_light`（§2.5）。
- `images` 新增 `kind`、`state`、`blob_sha256`、`blob_len`；v0.1 的 `png_sha256`/`png_byte_len` 更名为 `blob_sha256`/`blob_len`（v0.1 为未冻结草稿，本次为重命名，不构成对已发布契约的破坏）；`anchor`/`filename`/`link`/`time` 口径不变。
- 新增 §5 anchor offset 归一化公式（XML 与 SQLite 两条路径）、§6 解析复用边界、§7 各格式 truth 来源、§8 目录列表哈希定义、§9 报告 schema 与退出码。

### 11.3 扩展点与已知信息损失

- 后续新增字段只能追加在对象末尾，不改动既有字段名/顺序/类型；旧缺省值仍须显式序列化（§2.8）。
- `underline` 仅承载 `single`，`double` 未承载；`invisible` 为 bool，`h1..h6` 折叠层级信息损失；`indent` 仅存层级数值，GUI 边距换算归 T5.x；`foreground/background` 保持原始串（core-model §9、richtext-markup §9.1）。
- 空表、重复 unique_id、非 UTF-8/损坏 XML 恢复等边界见 ctd-schema §6；canonical 不为通过 diff 放宽这些口径。

## 12. 风险与未决项（交 A0 / B2 注意）

- **目录哈希无既有实现**：§8.2 为本提案，B2 落地后须补已知向量单测（空目录哈希、条目排序、分隔符字节）；若后续与上游 oracle 哈希口径冲突，按 `decisions.md` 流程修订。
- **`.ctb` anchor 计数来源**：`A_k` 须由该节点三表锚定行按 raw offset ASC 稳定排序（同 offset 表优先级 codebox→grid→image）后的枚举序号计数（`node.txt` 内联不含锚点元素）；若 truth/loaded 两侧排序/计数口径不一致会产生 offset diff，需在负向单测中覆盖。
- **多文件共享节点**：clone 内容一致性与去重口径依赖 T1.6 接口冻结；T1.6 未合并前不得在报告声称 multifile 全绿（T1.7 任务卡并行约定）。
- **`SourCherry` 兜底**：canonical 投影必须体现 header-only 兜底结果（readonly=1、`PARSING ERROR` 纯文本），不得尝试备份恢复或完整解析。

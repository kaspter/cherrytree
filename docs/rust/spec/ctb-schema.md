# `.ctb` SQLite schema 与旧库兼容矩阵（T1.2，v1.0）

> 目的：冻结 `.ctb` 只读加载的物理表结构、历史演进、旧 schema 兼容规则、与 `ct-core` 的映射以及 canonical 比对口径；T1.2、T1.7、T2.1 共享本文件。核心模型字段与位域语义以 `docs/rust/spec/core-model.md` v1.0 为准，canonical 信封/归一化以 `docs/rust/spec/canonical-dump.md` v0.1 为准。

## 0. 范围、证据与事实修正

**范围**：T1.2 只做 `.ctb` 只读加载；不写库、不执行 `_fix_db_tables`、不解析富文本 `node.txt` 的 XML（归 T1.4）、不实现 `.ctd`/多文件/加密读取（T1.3/T1.5/T1.6）。

**证据等级**：
- `[S]` 上游源码：`git show master:src/ct/ct_storage_sqlite.cc`（当前 DDL 41–120 行；`populate_treestore` 236–279 行；`_node_from_db` 446–526 行；`get_delayed_text_buffer` 532–557 行；`_image_from_db` 557–620 行；`_codebox_from_db` 604–648 行；`_table_from_db` 648–687 行；`_get_children_node_ids_from_db` 921–935 行；`_fix_db_tables` 1032–1056 行）；`git -C … log -p master -- src/ct/ct_storage_sqlite.cc` 47 个提交，另查 `future/src/ct/ct_storage_sqlite.cc` 18 个旧提交；`src/ct/ct_image.cc` 的 `sanitize_filename`（61fca359 引入）；`src/ct/ct_misc_utils.cc` 的 header anchor 正则。
- `[T]` fixtures 实测（只读）：`crates/ct-testkit/fixtures/test_документ.ctb`、`mimetype_ctb.ctb` 全部表行。

**事实修正**：上游 `_create_all_tables_in_db()` 实际创建 **6 张表**：`node`、`codebox`、`grid`、`image`、`children`、`bookmark`（`TABLE_NODE_CREATE`、`TABLE_CODEBOX_CREATE`、`TABLE_TABLE_CREATE`、`TABLE_IMAGE_CREATE`、`TABLE_CHILDREN_CREATE`、`TABLE_BOOKMARK_CREATE`）。计划正文/T1.2 验收口径写的“5 张表”是笔误；T1.2 读取器、兼容矩阵与 compare 均覆盖全部 6 张表（含 `bookmark`）。

## 1. 当前物理 schema（master @ 1d4923ea，v1.7.4 时代）

所有列均为 SQLite 动态类型；声明类型只反映写入习惯，读取按上游 `sqlite3_column_*` 语义转换。`master` 建表语句没有 FOREIGN KEY 子句（历史曾移除，见 §2）。

| 表 | 列（声明类型，顺序） | 说明 |
| --- | --- | --- |
| `node` | `node_id INTEGER UNIQUE`, `name TEXT`, `txt TEXT`, `syntax TEXT`, `tags TEXT`, `is_ro INTEGER`, `is_richtxt INTEGER`, `has_codebox INTEGER`, `has_table INTEGER`, `has_image INTEGER`, `level INTEGER`, `ts_creation INTEGER`, `ts_lastsave INTEGER` | 13 列；`node_id` 有 UNIQUE 索引；`is_ro`/`is_richtxt`/`level` 为位域 |
| `codebox` | `node_id INTEGER`, `offset INTEGER`, `justification TEXT`, `txt TEXT`, `syntax TEXT`, `width INTEGER`, `height INTEGER`, `is_width_pix INTEGER`, `do_highl_bra INTEGER`, `do_show_linenum INTEGER` | 10 列；`SELECT * … WHERE node_id=? ORDER BY offset ASC` |
| `grid` | `node_id INTEGER`, `offset INTEGER`, `justification TEXT`, `txt TEXT`, `col_min INTEGER`, `col_max INTEGER` | 6 列；`txt` 是完整 `<table …>…</table>` XML 片段（含 `col_widths`，light 变体含 `is_light="1"`） |
| `image` | `node_id INTEGER`, `offset INTEGER`, `justification TEXT`, `anchor TEXT`, `png BLOB`, `filename TEXT`, `link TEXT`, `time INTEGER` | 8 列；`anchor`/`filename`/`link`/`png`/`time` 复用承载 4 类图片/锚定对象；旧 ALTER 可能把 `time` 声明为 `TEXT`，旧 fixture 存 `REAL` |
| `children` | `node_id INTEGER UNIQUE`, `father_id INTEGER`, `sequence INTEGER`, `master_id INTEGER` | 4 列；根为 `father_id=0`；共享非主节点 `master_id > 0` 且不写 `node` 行（上游 `_write_node_to_db` 在 `master_id > 0` 时提前返回） |
| `bookmark` | `node_id INTEGER UNIQUE`, `sequence INTEGER` | 2 列；上游读取 `SELECT node_id FROM bookmark ORDER BY sequence ASC` |

上表 `children.master_id` 为 2024-02 新增；旧库为 3 列（`node_id,father_id,sequence`），其余表的旧列缺失见 §2/§3。

## 2. Schema 历史时间线与兼容矩阵

| 提交（日期） | 变更 | 对读取的影响 |
| --- | --- | --- |
| `9983e7d8`（2020-05-23，future 分支，后并入主线） | 增加 `_check_db_tables`/`_get_table_field_names`：检查并 `ALTER TABLE` 补 `node.ts_creation`、`node.ts_lastsave`（INTEGER）与 `image.filename`、`image.link`、`image.time`（TEXT） | 旧库可能没有这 5 列；早期版本读路径会补列 |
| `551237c2`（2020-08-09，gtkmm “future becomes present”） | master 路径基线：6 张表；`node` 含 ts 两列；`image` 含 filename/link/time，新表 `time INTEGER`；`children` 仅 3 列 | master 历史从该完整基线开始；`master -- src/ct/ct_storage_sqlite.cc` 后续 47 commits 中其余变更见下 |
| `157ef11e`（2020-10-18） | 修复 0.39→0.99 文件崩溃：`image.time` 读取由 `double` 改为 `time_t`/`sqlite3_column_int64` | 旧 0.39 文件 `image.time` 可能是 REAL（如 `mimetype_ctb.ctb` 的 `1565442560.3`）；读取按整型截断 |
| `edcf866a`（2020-12-31） | 不再在 `populate_treestore` 读路径调用 `_fix_db_tables`；仅写路径 `save_treestore` 在 `syncPending.fix_db_tables` 时补列 | 读旧库必须自行兼容缺列且不得改文件；本任务只读打开、仅在内存用默认值 |
| `7534c284`（2021-01-04） | `_node_from_db` 读路径 fallback：先查含 `ts_creation, ts_lastsave` 的列，prepare 失败则查旧列 | 旧库缺 ts 列可打开（当时 fallback 尚未含 `level`；`07fbfa28` 后修正为含 `level`） |
| `07fbfa28`（2021-09-19） | 启用 `level` 作为搜索排除位域（bit0 `exclude_me_from_search`，bit1 `exclude_children_from_search`）；读查询/fallback 增补 `level`；写路径写回位域 | 启动读取前必须能取到 `level`；`level` 旧值语义由“废弃列”变为位域 |
| `6628e886`/`e6b191a8`/`716cb517`（2022-11/12） | 轻量表（`is_light="1"`）与表 XML 结构演进 | 不改表列；`grid.txt` 内容/属性变化；`table_is_light` 需看 `<table>` 开标签属性 |
| `9f95476c`（2023-05-21） | 多文件存储/删除/插入逻辑重构 | 不改 `.ctb` 6 表列；`.ctb` 路径仍用既有表 |
| `6f8bc0ca`（2024-02-18） | 新增共享节点：`children` 增列 `master_id INTEGER`；`_node_from_db(node_id, master_id, …)` 在 `master_id > 0` 时以 `master_id` 查 `node` 行并设置 `sharedNodesMasterId`；共享非主节点不写 `node` 行 | 旧库无 `master_id`（3 列）→ 所有节点 `shared_master_id=None`；新库按 `master_id>0` 查主节点行；`NULL`/`0`/负值均视为非共享 |
| `e32309e6`（2024-03-25） | 修复从含共享节点的 sqlite 文档导入 | 强化共享节点读取兼容；master_id 继承数据/内容的语义不变 |
| `4902af45`（2026-11-29） | `is_richtxt` 位域新增 bit27 italic、bit28 underline、bit29 strike | 不改表列；旧文件这些位为 0；`ct-core` 位域解码覆盖 |
| `61fca359`（2026-10-31） | 安全修复：`CtImageEmbFile` 构造/显示使用 `sanitize_filename` 剥离路径分隔符等 | T1.2 core 契约约定 `file_name=filename` 原文保留；消费/导出层须按上游规则消毒后再落盘，避免路径穿越（见 §4.4） |

**旧库兼容矩阵（T1.2 读取器决策）**：

| 表/列 | 缺失时上游行为 | T1.2 读取器行为 | 是否要求该列存在 |
| --- | --- | --- | --- |
| 6 张表本身 | 查询 prepare 失败 → 加载失败 | `StorageError::MissingTable` | 是 |
| `node.node_id,name,txt,syntax,tags,is_ro,is_richtxt,has_codebox,has_table,has_image,level` | 主/fallback 查询失败 → 加载失败；`_fix_db_tables` 不补 `level` 等 | `StorageError::MissingColumn` | 是（旧 fallback 的 `level` 缺失同样失败） |
| `node.ts_creation`、`node.ts_lastsave` | 主查询 prepare 失败后 fallback 不含 ts 列，两项按缺省读 | 列存在则读值；缺失列或 NULL/非数值 → `0`（不报错） | 否（可选列，独立判断） |
| `image.node_id,offset,justification,anchor,png` | `SELECT *` 后按下标读取 0..4 | 必需；缺列报错 | 是 |
| `image.filename`、`image.link` | 旧库 `SELECT *` 列数少，`sqlite3_column_text` 越界返回 NULL → 空串 | 缺失/NULL → `""`；`anchor` 分类按空 filename 继续 | 否（可选列） |
| `image.time` | 旧库越界 `sqlite3_column_int64` 返回 0；旧 REAL/TEXT 动态类型转 i64 | 缺失/NULL → `0`；INTEGER 原值；REAL 向零截断；TEXT 按 SQLite 数值前缀解析并截断 | 否（可选列） |
| `children.master_id` | `SELECT node_id, master_id …` prepare 失败后 fallback `SELECT node_id …`，视为无共享 | 缺失/NULL/`<=0` → `None`；`>0` → `Some(NodeId(master_id))` | 否（可选列） |
| 所有其他表列（`codebox` 10 列、`grid` 6 列、`bookmark` 2 列、`children` 3 基础列） | 查询失败 | `StorageError::MissingColumn` | 是 |

说明：
- 上游 `_fix_db_tables` 的 ALTER 语句把 `image.time` 声明为 `TEXT`，而新表 DDL 声明 `INTEGER`；两种声明以及旧 fixture 的 `REAL` 数据在 SQLite 中都可表示；T1.2 统一按 `sqlite3_column_int64` 语义转 `i64`，原始存储类保留在 `RawTables` 供 exact diff。
- `mimetype_ctb.ctb` 是旧 schema 证据：`children` 只有 3 列（`PRAGMA table_info`=3），`node.ts_creation/ts_lastsave` 与 `image.time` 存 REAL（如 `1564836930.1`、`1565442560.3`）；`syntax` 与 JSON 文本也不同。
- 读路径不做 `_fix_db_tables`，不修改 SQLite 文件（单测 `ctb_read_open_is_read_only_and_does_not_alter_legacy_schema` 校验 `sqlite_master` 前后一致）。

## 3. 读取校验与原始快照

1. 以 `SQLITE_OPEN_READ_ONLY` 打开 `.ctb`（不传写标志）。
2. 执行 `PRAGMA quick_check`：结果不是单独一行 `ok` → `StorageError::CorruptDatabase`。
3. 逐表检查存在性（`sqlite_master WHERE type='table' AND name=?`）并读取 `PRAGMA table_info(<table>)` 实际列名；按 §2 矩阵校验必需列。
4. 读取 6 表全部行到 `RawTables`，每表保存 `columns`（`PRAGMA table_info` 顺序）与 `rows`（原始 SQLite 存储类）：
   - `RawCell::{Null, Integer(i64), Real(f64), Text(String), InvalidText(Vec<u8>), Blob(Vec<u8>)}`；`InvalidText` 保留非 UTF-8 TEXT 原始字节，不丢失信息。
   - 原始行顺序固定为 canonical 顺序：`node` by `node_id`；`codebox`/`grid`/`image` by `node_id, offset`；`children` by `father_id, sequence, node_id`；`bookmark` by `node_id, sequence`。
   - `RawTables` 是 T1.2 compare 与后续 T1.7 exact truth 的无损快照；模型不能表示的细节（`children.master_id` NULL vs `0`、REAL 时间戳、未知保留位、非法 flag 与表行不一致、共享节点无 node 行）都在此保留。

错误枚举见 `ct_storage::ctb::StorageError`：`Sqlite`、`CorruptDatabase`、`MissingTable`、`MissingColumn`、`MissingNode`、`InvalidTree`、`InvalidAnchorOffset`、`Core`。

## 4. 映射到 `ct-core` 模型

读取器入口：`ct_storage::ctb::read::load_ctb(&Path) -> Result<CtbLoadResult, StorageError>`；`CtbLoadResult { document, schema, raw }`，其中 `document.storage_kind = Some(StorageKind::Ctb)`。

### 4.1 `node` 元数据

- 14 个语义字段来自 `node` 行：`name`、`syntax`、`tags` 为文本（NULL/缺失→`""`）；`ts_creation`/`ts_lastsave` 为 i64（缺列/NULL→`0`）。
- 位域（详见 `core-model.md` §2）：
  - `is_ro`：bit0 `is_readonly`；`custom_icon_id = raw >> 1`。
  - `is_richtxt`：bit0 `is_rich`（由 `syntax == "custom-colors"` 派生，`NodeData::is_rich_text()` 不从该位反推）；bit1 bold；bit2 foreground_set；bits3..26 RGB24；bit27 italic；bit28 underline；bit29 strike。解码调用 `apply_is_richtxt_bits(IsRichtxtBits::from_bits_retain(raw as u32))`，未识别高位保留在位域类型中。
  - `level`：bit0 `exclude_me_from_search`；bit1 `exclude_children_from_search`。
- 模型不保存 `has_codebox/has_table/has_image` 原始整数，而由 `NodeContent::{has_codebox,has_table,has_image}` 派生；当原始 flag 与表行不一致时，`RawTables` 保留原始值，`Document` 只体现加载到的锚定对象。

### 4.2 节点树与共享节点

- `children` 行按 `father_id` 分组，组内按 `sequence ASC, node_id ASC` 排序；从 `father_id=0` 深度优先遍历（显式栈，不递归），对每个子节点调用 `NodeTree::append_child`；`sequence` 在 `NodeTree` 中归一化为 1-based 兄弟位置（与上游 `++child_sequence` 一致）。
- 可见节点重复出现（`node_id` 重复或环）→ `InvalidTree`；不可达的孤立 `children`/`node` 行按上游行为不进入 `Document`（仍在 `RawTables`）。子节点的真实父节点缺失时由 `append_child` 报错（不会静默丢节点）。
- **共享节点**：
  - 解析 `node_id` 自身用于树位置；属性/内容来源 `source_id = master_id.unwrap_or(node_id)`（`master_id > 0` 时用主节点）。
  - 用 `node` 表中 `source_id` 的行解码 `NodeData` 与 `NodeContent`，共享节点 clone 主节点的数据/内容并设置 `shared_master_id = Some(master)`；共享非主节点自身无 `node` 行（fixture `test_документ.ctb` 的 `(node_id=10, father_id=0, sequence=4, master_id=5)` 即此情形）。
  - 锚定对象按 `source_id` 查表；共享非主节点不单独加载其 `node_id` 的锚定对象。`source_id` 无 `node` 行 → `MissingNode(source_id)`。
- `bookmark`：读 `node_id, sequence` 为 `Bookmark`；模型顺序按 `(sequence, node_id)`（贴近上游 `ORDER BY sequence ASC`）；`Document::sorted_bookmarks()` 提供 canonical `(node_id, sequence)`。

### 4.3 锚定对象（`codebox`/`grid`/`image`）

- 仅当来源节点的 `has_codebox`/`has_table`/`has_image` 非 0 时分别读取 `codebox`/`grid`/`image` 中 `node_id = source_id` 的行（与上游 `get_delayed_text_buffer` 的惰性加载门槛一致）；行按 `offset ASC`，组间按 codebox→grid→image 顺序追加后对 `char_offset` 做稳定排序。
- `justification`：空串/NULL/未知值 → `Justification::Left`（已知 `left|center|right|fill` 正常解析）。
- `offset` 必须非负且 `<= NodeContent::char_len()`；否则 `InvalidAnchorOffset`。T1.2 的文本是下文 §4.5 的原始占位文本，其 char 长度不短于 T1.4 解析后的正文长度，作为契约 §5.3 不变量的前置校验。
- `codebox`：10 列一一映射到 `CodeBox`（`txt→text`、`syntax→syntax`、`width/height→i32`、`is_width_pix/do_highl_bra/do_show_linenum → bool` 非 0 为真）。
- `grid`：6 列映射到 `Table { char_offset, justification, text=txt 原样, col_min, col_max }`；`txt` 完整保留 XML 片段。`TableLight` vs `TableHeavy` 由 `<table …>` 开标签是否存在 `is_light="1"`（单/双引号均接受）决定；T1.2 不解析/验证表格 XML 结构（归 T1.4）。
- `image` 行严格按 `core-model.md` §5.2 判定：
  1. `anchor != ""` → `ImageAnchor`；若 `anchor` 满足 `^h([1-6])-\d+$`，`link` 含 `"state:coll"` → `Collapsed`，否则 `Expanded`；否则 `state=None`。
  2. `filename == "__ct_special.tex"` → `ImageLatex`，`latex = png blob` 按 UTF-8 文本解码（非法 UTF-8 用 lossy 替换；原始字节在 `RawTables`）。
  3. `filename != ""` → `ImageEmbFile`，`file_name` 原样保存 `filename`（上游 `CtImageEmbFile` 构造时执行 `sanitize_filename`，T1.2 不改 `core-model.md` 的字段映射；提取/导出层必须按上游消毒规则处理路径分隔符/`.`/`..` 等）。
  4. 否则 → `ImagePng`，`png=png blob`（NULL→空 Vec），`link=link`。
  - `Anchor` 优先于 `filename`；旧库缺 `filename/link/time` 时按空串/0 继续上述判定。

### 4.4 旧库类型转换

- 文本列按 `sqlite3_column_text` 语义：NULL/缺列 → `""`；INTEGER/REAL → 十进制字符串；非 UTF-8 TEXT/BLOB → lossy UTF-8（原文保存在 `RawCell`）。
- 整数列按 `sqlite3_column_int64` 语义：NULL/缺列 → `0`；INTEGER 原值；REAL 向零截断；TEXT 先尝试完整 `i64`/`f64` 解析，再取数值前缀后截断；BLOB → `0`。
- 因此旧 fixture `mimetype_ctb.ctb` 的 `ts_creation=1564836930.1 → 1564836930`、`ts_lastsave=1565440047.14 → 1565440047`、`image.time=1565442560.3 → 1565442560`；新 fixture 的整数时间戳原样保留。

### 4.5 富文本的过渡占位（T1.2 边界）

T1.2 未实现 `ct-format` 富文本 XML 解析，因此 `NodeContent.blocks` 对所有节点统一由 `NodeContent::from_plain_text(node.txt)` 生成：非空文本为 1 个 unstyled span，保留 `node.txt` 原始字节解码内容（`syntax == "custom-colors"` 的节点此时 `plain_text()` 仍是完整 XML 标记文本，不是规范化 IR）。锚定对象仍按 §4.3 加载并保持 offset 顺序。T1.4 必须用规范化 blocks/spans 替换该占位；T1.7/写入端做 exact table 对比时必须以 `RawTables` 或原始 `node.txt` 为准，不能把占位文本当作最终富文本语义。

## 5. Canonical 比对（T1.2 最小 `ct-testkit compare`）

- 命令：`cargo run -p ct-testkit -- compare --fixture <name-or-path> [--with-timestamps]`；T1.2 仅接受 `.ctb`，其他扩展名明确报错（T1.7 扩展全格式与全量 fixtures）。
- 真值路径：`ct-testkit` 通过自己的 rusqlite 只读查询直接读取原 6 表（不复用 `ct-storage` 读取函数）；加载路径：`ct_storage::ctb::load_ctb`（同时验证 `Document` 投影可完成），取其 `RawTables` 快照。
- 两侧分别按 `canonical-dump.md` §2/§3/§4 构造 `document` 载荷（`storage_kind="ctb"`、6 个数组、固定排序、JSON Pointer diff）：
  - 时间戳 `ts_creation/ts_lastsave/time` 默认归一化为字面量 `"<TS>"`；`--with-timestamps` 保留原 `RawCell` 值（INTEGER/REAL/TEXT/NULL/缺失列→0）。
  - `image.png` 输出 `png_sha256` + `png_byte_len`；NULL/缺失/空 blob → `("", 0)`；非空 → SHA-256 小写 hex 与字节数。
  - 文本 NULL 保持 JSON `null`，空串保持 `""`；非 UTF-8 文本 → `{"hex":"<hex>"}`。
  - `is_ro/is_richtxt/level` 同时输出 `raw` 整数与解包字段；`has_*` 输出布尔（非 0 为 true）。
  - `children.master_id`：列存在时保留原始 `null`/整数（`NULL` 与 `0` 不等价）；列缺失（旧 3 列 schema）时输出 `0`（模型默认“非共享”）。
  - `image.filename`/`link` 缺失时输出 `""`；`image.time` 缺失时归一化为 `"<TS>"`（`--with-timestamps` 时 `0`）。
- 比较：规范化 JSON 逐值精确相等则 `exact=true, difference_count=0`，退出码 0；否则输出按 JSON Pointer 的差异数组并以失败退出。
- 验收基线（2026-12-26）：
  - `test_документ.ctb`：`exact=true`，0 diffs（6 表：node 9 行、children 10 行含 shared `(10,0,4,5)`、bookmark 2、codebox 1、grid 2、image 4）。
  - `mimetype_ctb.ctb`：`exact=true`，0 diffs（旧 3 列 children、REAL 时间戳、无 `is_light` 的旧 grid XML）。

## 6. 下游约束与未决项

- **T1.3/T1.6**：`.ctd`/多文件读取复用 `ct-core` 模型；`NodeContent.blocks` 占位约定只适用于 T1.2，T1.4 解析器接管富文本。
- **T1.4**：解析 `node.txt`（rich XML）为规范化 blocks/spans，移除 §4.5 占位；校验/归一化 `grid.txt` XML；保持 `Table.text` 原始字符串以支撑 exact diff。
- **T1.7**：扩展 `ct-testkit compare` 到全部 fixtures/格式，决定 canonical `document` 的最终字段数值类型（例如 raw canonical 是否仍需 `Value` map 的字段顺序），并复用 `RawTables` 作为 `.ctb` truth。
- **T2.1**：写入端在写路径按上游 `_fix_db_tables` 规则补列（`node.ts_creation/ts_lastsave` INTEGER、`image.filename/link` TEXT、`image.time` TEXT、`children.master_id` INTEGER），保持旧字段含义；共享节点（`master_id>0`）不写 `node` 行、只写 `children` 行。
- **安全**：`EmbeddedFile.file_name` 当前保留原始 `filename`；后续 file extraction/UI 必须调用与上游 `sanitize_filename` 等价的 basename 消毒，禁止直接作为路径拼接。
- **未决/边界**：`level` 缺失的极旧库（早于 master 可见历史）上游也无 fallback，本读取器同样报 `MissingColumn`；`grid.txt` XML 结构合法性不在 T1.2 校验范围；未知 `justification` 归一到 `Left`（上游未定义新 token）。
# `.ctb` SQLite 写入规格（T2.1，v1.0，A 阶段冻结）

> 状态：**spec v1.0（A 阶段定稿，供 B 实现）**。写域：`docs/rust/spec/ctb-write.md`；B 阶段代码写域见任务卡 `docs/rust/plan/tasks/T2.1.md`。
> 上游基线：`giuspen/cherrytree` `master @ 1d4923ea`（v1.7.4 时代）。核心模型字段/位域/不变量以 `docs/rust/spec/core-model.md` v1.0 为准；物理 schema 与读侧兼容矩阵以 `docs/rust/spec/ctb-schema.md` v1.0 为准；富文本 markup token/渲染规则以 `docs/rust/spec/richtext-markup.md` v1.0 为准；anchor offset 归一化与逆变换以 `docs/rust/spec/canonical-dump.md` v1.0 §5 为准；已知差异口径见 `docs/rust/spec/known-diffs.md`。
> 本文件只冻结 **`.ctb` 写入契约**（API、六表映射、逆变换、事务与原子替换、错误矩阵、差异处置、测试向量、下游约束）；不实现代码，不改动读取器、ct-core、ct-format、fixtures 与门禁脚本。

## 0. 范围、证据等级与复现命令

### 0.1 范围

- 输入：合法的 `ct_core::Document`（由 T1.1 模型承载，T1.2/T1.3/T1.6 读入或上层构造）。
- 输出：自包含的单文件 SQLite `.ctb`（当前 6 表 schema），可被原版 `cherrytree` CLI 读入导出，读回后语义与输入 `Document` 相等（D1 语义等价口径，见 `acceptance.md`）。
- 不做：`.ctd`/多文件/加密容器/备份/配置（T2.2/T2.3/T2.5/T2.6）；不修改 `read.rs` 既有读取行为与错误契约；不引入 `unsafe`；不引入 baseline 外三方依赖（仅 workspace 既有依赖 + 本地 path `ct-format`）。

### 0.2 证据等级

| 标记 | 含义 |
| --- | --- |
| [S] | 上游源码：`git show master:src/ct/ct_storage_sqlite.cc`（DDL、`save_treestore`、`_write_node_to_db`、`_write_bookmarks_to_db`、`_fix_db_tables`）、`ct_storage_control.cc`、`ct_const.h`、`ct_image.cc`（四类图片 `to_sqlite`）、`ct_codebox.cc`、`ct_table.cc` |
| [H] | 既有规格：core-model / ctb-schema / canonical-dump / richtext-markup / known-diffs / T2.1 任务卡 |
| [T] | fixtures 实测：`crates/ct-testkit/fixtures/test_документ.ctb`、`mimetype_ctb.ctb`（只读抽样） |
| [R] | 由规格推理或实现约定，尚无独立运行期证据 |

### 0.3 上游取证命令（仓库根目录）

```bash
git show master:src/ct/ct_storage_sqlite.cc | sed -n '32,120p'    # 六表 DDL 与 INSERT 语句
git show master:src/ct/ct_storage_sqlite.cc | sed -n '290,400p'   # save_treestore 遍历/写流程
git show master:src/ct/ct_storage_sqlite.cc | sed -n '718,910p'   # _write_node_to_db：children/位域/节点行/锚点
git show master:src/ct/ct_storage_sqlite.cc | sed -n '1032,1056p' # _fix_db_tables 补列清单
git show master:src/ct/ct_image.cc   | sed -n '165,190p;295,320p;451,468p;956,982p'  # 四类 image to_sqlite
git show master:src/ct/ct_codebox.cc | sed -n '363,383p'          # codebox to_sqlite
git show master:src/ct/ct_table.cc    | sed -n '283,308p'          # grid to_sqlite
```

### 0.4 与上游的实现口径差异（先声明）

- 上游普通 `.ctb` 保存是直接打开目标库、逐条隐式事务写入（`save_treestore` 不显式 `BEGIN/COMMIT`）；本实现按任务卡要求采用**同目录临时文件 + 显式事务 + 关闭同步 + 原子 rename** 的更严格原子性（§8），写出版本对原版读取器完全透明。
- 上游 `_fix_db_tables` 只在“更新既有旧库”时补列；本任务总是新建当前 schema 数据库，写路径不执行 ALTER（§2）。

## 1. 冻结公开 API

### 1.1 入口函数（冻结签名）

导出位置：`ct_storage::ctb`（`crates/ct-storage/src/ctb/mod.rs` 仅追加导出，不改 `read.rs`）。

```rust
/// Persist the given [`ct_core::Document`] as a single-file `.ctb` SQLite document.
///
/// The target is replaced atomically: all rows are written into a temporary
/// file in the same directory, committed and synchronized, then renamed over
/// `path`. A failure leaves any pre-existing target file byte-identical.
pub fn save_ctb(path: impl AsRef<Path>, document: &Document) -> Result<(), CtbWriteError>;
```

- `path`：目标 `.ctb` 路径；父目录必须已存在；目标文件本身可以已存在（覆盖替换），也可以不存在（rename 直接创建）。
- `document`：不可变借用；写入过程不修改模型。
- 返回 `Ok(())` 仅在目标文件已包含完整、可被 `load_ctb` 读回的数据库之后；中途任何错误不承诺半成品文件留在目标路径。

### 1.2 可选内部步骤（允许单测调用，不强制导出）

B 可在 `ctb` 模块内追加仅供单测/复用的纯函数或内部步骤；建议冻结如下形式（命名/可见性可按实现微调，但语义不得变）：

```rust
// 可选：在已打开的临时连接内完成全部六表写入（不负责事务/rename/清理）。
pub(crate) fn write_ctb_tables(conn: &rusqlite::Connection, document: &Document) -> Result<(), CtbWriteError>;

// 可选：纯函数——把节点 anchors 的归一化 offset 逆变换为 SQLite raw offset（§5.1）。
// 入参为某节点全部持久化 anchors（已按 §5.1 键排序）；返回与之一一对应的 raw offset。
pub(crate) fn inverse_anchor_offsets(anchors: &[AnchoredObject]) -> Vec<i64>;
```

不强制导出额外构造器；除 §1.1 入口与 `CtbWriteError` 外，`ct_storage::ctb` 公开 API 最小化。

### 1.3 错误类型（冻结）

```rust
/// Errors raised while writing a `.ctb` document.
#[derive(Debug, thiserror::Error)]
pub enum CtbWriteError {
    /// Filesystem / path failure: parent directory missing or not a directory,
    /// permission denied, rename/sync failure, IO failure on the temp file.
    #[error("ctb io error: {0}")]
    Io(#[from] std::io::Error),

    /// SQLite open / DDL / bind / step / commit failure.
    #[error("ctb sqlite error: {0}")]
    Sqlite(#[from] rusqlite::Error),

    /// Rich-text markup produced by `ct_format::render_node_markup` failed (only
    /// reachable if renderer returns a markup construction error; the renderer
    /// currently owns its own panic-free contract).
    #[error("ctb markup error: {0}")]
    Markup(#[from] ct_format::FormatError),

    /// The in-memory document cannot be persisted: dangling shared master,
    /// anchor offset outside the node text, unsupported model field, or an
    /// inconsistent tree invariant that cannot be serialized.
    #[error("invalid document: {0}")]
    InvalidDocument(String),

    /// Error propagated from `ct-core` tree / model operations.
    #[error("ctb core model error: {0}")]
    Core(#[from] ct_core::CoreError),
}
```

契约：

- `Debug + Error`；通过 `thiserror` 派生 `Send + Sync + 'static`；所有变体满足 `Send + Sync + 'static`。
- **不 panic**：任何非法输入、编码边界、资源耗尽路径都转为错误返回，不触达 `unwrap/expect/panic!`（`forbid(unsafe_code)` 保持）。
- 不使用 `#[non_exhaustive]`：B 实现与 C 审查可按变体完整匹配；后续若追加变体，走 A0 变更流程。
- 错误消息只带节点 id / 路径 / 表名等上下文，不泄漏整段富文本或口令。

### 1.4 依赖边界

- `ct-storage` `Cargo.toml` 允许追加 `ct-format = { path = "../ct-format" }`（用于 `render_node_markup`）；`Cargo.lock` 仅本地 path 依赖边变化。
- 复用既有 `ct-core`、`rusqlite`、`tempfile`、`thiserror`、`quick-xml`；不新增其他三方 crate。

## 2. 目标物理 schema（当前 schema，fresh database）

写路径新建数据库时按上游 `TABLE_*_CREATE` 建全部 6 表，列名、声明类型、列顺序与上游 DDL 逐字一致（[S] `ct_storage_sqlite.cc:32-120`；列口径同步 `ctb-schema.md` §1）。

| 表 | 列（声明类型，顺序，冻结） |
| --- | --- |
| `node` | `node_id INTEGER UNIQUE`, `name TEXT`, `txt TEXT`, `syntax TEXT`, `tags TEXT`, `is_ro INTEGER`, `is_richtxt INTEGER`, `has_codebox INTEGER`, `has_table INTEGER`, `has_image INTEGER`, `level INTEGER`, `ts_creation INTEGER`, `ts_lastsave INTEGER` |
| `codebox` | `node_id INTEGER`, `offset INTEGER`, `justification TEXT`, `txt TEXT`, `syntax TEXT`, `width INTEGER`, `height INTEGER`, `is_width_pix INTEGER`, `do_highl_bra INTEGER`, `do_show_linenum INTEGER` |
| `grid` | `node_id INTEGER`, `offset INTEGER`, `justification TEXT`, `txt TEXT`, `col_min INTEGER`, `col_max INTEGER` |
| `image` | `node_id INTEGER`, `offset INTEGER`, `justification TEXT`, `anchor TEXT`, `png BLOB`, `filename TEXT`, `link TEXT`, `time INTEGER` |
| `children` | `node_id INTEGER UNIQUE`, `father_id INTEGER`, `sequence INTEGER`, `master_id INTEGER` |
| `bookmark` | `node_id INTEGER UNIQUE`, `sequence INTEGER` |

- 无 FOREIGN KEY 子句；除 `node.node_id`/`children.node_id`/`bookmark.node_id` 的 UNIQUE 约束外不建额外索引（与上游一致）。
- 文本/整数字段全部按上游 `INSERT INTO ... VALUES(?,...)` 位置绑定；不依赖列名绑定。
- 旧 schema 读入的 `Document`（如 `mimetype_ctb.ctb`）写出时一律落到当前 schema：`children.master_id` 列存在、`node.ts_creation/ts_lastsave` 与 `image.time` 以 INTEGER 写入；读侧已把 REAL 时间戳向零截断为 i64（`ctb-schema.md` §4.4），写侧不再保留 REAL 存储类。不执行 `_fix_db_tables` 式 ALTER。

## 3. 树遍历与 `children` 行映射

### 3.1 遍历顺序

- 以 `Document.tree` 为准：从 `NodeId::ROOT` 子列表开始，**深度优先前序**（`NodeTree::preorder()` 顺序）；每个父节点的子列表按模型兄弟顺序。
- 顶层节点 `father_id = 0`；其余节点 `father_id = parent.raw()`。
- `children.sequence` 为同父兄弟列表内 **1-based 位置**（`NodeTree::sequence_of()` 语义），顺序由模型子列表位置派生，不二次排序。

### 3.2 `children` 行字段

| `children` 列 | 写值 |
| --- | --- |
| `node_id` | 当前节点 `id.raw()`（>0） |
| `father_id` | 父节点 `raw()`；根的子节点为 `0` |
| `sequence` | 同父兄弟 1-based 序号 |
| `master_id` | `shared_master_id = Some(master)` → `master.raw()`；`None` → `0`（见 §3.4） |

### 3.3 共享非主节点（冻结）

- 对 `shared_master_id = Some(master)` 的条目：**只写 `children` 行**，不写 `node` 行，也不向 `codebox/grid/image` 表写该节点归属的任何锚点行（对齐上游 `_write_node_to_db`：children 行插入后 `if (master_id > 0) return;`，[S] `ct_storage_sqlite.cc:771-773`）。children 行的 `father_id/sequence` 取共享条目自身在模型树中的位置，不复制 master 的父/序（fixture 实测：克隆节点 10 为 `(10, 0, 4, 5)`）。
- 锚定对象只挂在主节点（master）名下；读侧共享条目克隆主节点的 `data/content`（`ctb-schema.md` §4.2），写侧不重复落盘。
- 校验：`Some(master)` 必须指向树中存在的节点；指向不存在节点 → `InvalidDocument("dangling shared master ...")`（上游读侧容忍悬空，写侧拒绝，避免产出不可回读的库；R 决策）。
- 共享条目自身在模型中保留的 `data/content`（`core-model.md` §7.6）不持久化。

### 3.4 `master_id` 的 NULL vs 0 口径

- 模型层无法区分上游 `NULL` 与 `0`（已知 H-08；`core-model.md` §2.2）。写侧统一把 `None` 绑定为 INTEGER `0`，**不写 SQL NULL**。
- 后果（记录，不算回归）：把含 `NULL` master_id 的旧库读入再写出，canonical `--with-timestamps` 真值投影中 `master_id` 会由 `null` 变 `0`；语义等价口径（D1）下不判差异。

## 4. `node` 行写映射

仅对非共享条目（§3.3）写 `node` 行。字段映射（[S] `ct_storage_sqlite.cc:759-905`；解码反向往 `core-model.md` §3.1）：

| `node` 列 | 写值 |
| --- | --- |
| `node_id` | `id.raw()` |
| `name` | `data.name` 原文（空串写 `""`；不做 trim/归一化） |
| `txt` | 富文本节点：`render_node_markup(content)` 输出（§6.1）；纯文本节点：`content.plain_text()`（§6.2） |
| `syntax` | `data.syntax` 原文（空串保持 `""`；不擅自改写 `plain-text`） |
| `tags` | `data.tags` 原文 |
| `is_ro` | `data.is_ro_bits().bits()`（bit0 `is_readonly`；`custom_icon_id << 1`） |
| `is_richtxt` | `data.is_richtxt_bits().bits()`（bit0 rich 由 `syntax == "custom-colors"` 派生；bit1 bold；bit2 fg_set；bits3..26 RGB24；bit27 italic；bit28 underline；bit29 strike） |
| `has_codebox` | 派生：`content.has_codebox()`（`AnchoredObject::CodeBox` 存在）→ `1`，否则 `0` |
| `has_table` | 派生：`content.has_table()`（`TableHeavy`/`TableLight` 存在）→ `1`，否则 `0` |
| `has_image` | 派生：`content.has_image()`（`ImagePng/Anchor/Latex/EmbFile` 存在）→ `1`，否则 `0` |
| `level` | `data.level_bits().bits()`（bit0 exclude_me；bit1 exclude_children） |
| `ts_creation` | `data.ts_creation`（i64 Unix 秒，原值；不查系统时钟） |
| `ts_lastsave` | `data.ts_last_save`（i64 Unix 秒，原值） |

### 4.1 位域编码约束

- 位域直接复用 `NodeData::is_ro_bits()/is_richtxt_bits()/level_bits()`（`core-model.md` §3.1 冻结）；写侧不手工拼位、不丢失未识别保留位。
- `is_richtxt` 的 rich 位只从 `syntax == RICH_TEXT_SYNTAX` 派生；不得由 bold/italic 等风格位反推（对齐 `NodeData::is_richtxt_bits()` 实现）。
- `foreground_rgb24 = None` 时 fg_set 位为 0；`Some(Rgb24(0))` 为显式黑色，fg_set=1、rgb=0。
- 时间戳原样写 i64；`0` 保持 `0`，不补当前时间。

### 4.2 空内容节点

- `blocks` 为空、anchors 为空：`has_*` 全 `0`；行照常写入（节点标题/元数据仍落盘）。`txt` 按 §6.3：纯文本为 `""`，富文本为空节点 XML 包装。
- 不因为正文为空而省略节点行。

## 5. 锚定对象逆变换与三表写映射

### 5.1 offset 逆变换（冻结公式）

- 模型内 `AnchoredObject.char_offset()` 是**归一化 offset** `O_k`（不含锚点占位，`canonical-dump.md` §5）。SQLite `offset` 列是 GTK buffer offset `R_k`，每个此前出现的锚点控件占 1 个占位字符。
- 对单个节点，先把其全部持久化 anchors 按下述键做**稳定排序**：
  1. `O_k` 升序；
  2. 平票按表优先级：`codebox = 0` → `grid = 1` → `image = 2`（对齐读侧 `ctb-schema.md` §4.3 与 canonical-dump §5.2）；
  3. 仍相同保持模型原顺序（稳定排序）。
- 枚举序号 `k = 0, 1, …, m-1`（0-based），逆变换：

  ```text
  R_k = O_k + k
  ```

  - `R_k` 绑定为 INTEGER；`O_k` 为 usize，`k` 为序号；求和不溢出（usize/i64 边界内，超界按 `InvalidDocument` 处理）。
- 不变量校验：写出前每个 `O_k <= content.char_len()`；违反 → `InvalidDocument("invalid anchor offset ...")`。
- 实测向量（对齐 `canonical-dump.md` §5.4，`test_документ.ctb` node5）：归一化 `28,38,47,48,57,74,92`，k=0..6 → raw `28,39,49,51,61,79,98`，与 fixture 三表行一致。

### 5.2 `codebox` 行（`AnchoredObject::CodeBox`）

| `codebox` 列 | 写值 |
| --- | --- |
| `node_id` | 主节点 id |
| `offset` | §5.1 逆变换后的 raw offset |
| `justification` | `justification.as_str()`（`left/center/right/fill`；`Left` 显式写 `"left"`，与 fixture 一致） |
| `txt` | `codebox.text` 原文 |
| `syntax` | `codebox.syntax` 原文 |
| `width` | `codebox.width`（i32 → i64 绑定） |
| `height` | `codebox.height` |
| `is_width_pix` | `width_in_pixels` 非 0 → `1`，否则 `0` |
| `do_highl_bra` | `highlight_brackets` 非 0 → `1`，否则 `0` |
| `do_show_linenum` | `show_line_numbers` 非 0 → `1`，否则 `0` |

### 5.3 `grid` 行（`TableHeavy` / `TableLight`）

| `grid` 列 | 写值 |
| --- | --- |
| `node_id` | 主节点 id |
| `offset` | §5.1 逆变换 raw offset |
| `justification` | `justification.as_str()` |
| `txt` | `table.text` **原样**完整 XML 片段（含 `<?xml …?>`、`col_widths`、行列、结尾换行；不重建、不规范化、不重排实体） |
| `col_min` | `table.col_min` |
| `col_max` | `table.col_max` |

- 轻/重表区别只在变体；`is_light="1"` 承载在 `table.text` 的 `<table>` 开标签内，`grid` 表无独立列。写侧不替 `TableLight` 注入 `is_light="1"`，也不从 `TableHeavy` 删除该标记——保真写出模型文本；若合成模型出现“变体与文本标记不一致”，按 `InvalidDocument` 或保留原样（R 决策：优先保真，不一致案例记入报告，不擅自改写 XML）。
- 上游 `col_min` 历史上是 vestigial 字段（`ct_table.cc:304` 注释 “todo get rid of column min”）；写侧以模型 `col_min/col_max` 原值落盘。

### 5.4 `image` 行（四类，判定逆映射）

写侧按模型变体直写，不做读侧的 anchor/filename 反推；四类与列填充严格对齐上游各 `to_sqlite`（[S] `ct_image.cc:165-190,295-320,451-468,956-982`）：

| 变体 | `anchor` | `png` | `filename` | `link` | `time` |
| --- | --- | --- | --- | --- | --- |
| `ImagePng` | `""` | `png` 原始字节（空 blob 绑定 0 长度 BLOB） | `""` | `png.link` 原文 | `0` |
| `ImageAnchor` | `anchor_name` 原文 | 0 长度 BLOB（NULL 等价） | `""` | `Collapsed` → `"state:coll"`；`Expanded`/`None` → `""` | `0` |
| `ImageLatex` | `""` | `latex` 的 UTF-8 字节 | `"__ct_special.tex"` | `""` | `0` |
| `ImageEmbFile` | `""` | `blob` 原始字节 | `file_name` 原文（**不消毒**，见 KD-04） | `""` | `time`（i64 Unix 秒） |

- `ImageAnchor.state`：`Collapsed` 写 `link = "state:coll"`（长度 10，与上游一致）；`Expanded`/`None` 写空串。state 只在 header 锚点语义下有意义，写侧不校验锚点名正则，忠实模型值。
- `Link` transient 视图（`AnchoredObject::Link`）**不持久化**；它只存在于搜索/临时视图，写侧忽略（`core-model.md` §5.3）。
- BLOB 绑定：空 blob 绑定 0 长度；不绑定 SQL NULL（上游 anchor/latex 绑 nullptr/0 长度；读侧 NULL 与空 blob 都解码为空，语义等价）。

### 5.5 锚点行归属与去重

- 锚点行 `node_id` 一律为所属主节点 id；共享非主节点不产生锚点行（§3.3）。
- 同一节点内 anchors 的表归属由变体决定：`CodeBox` → `codebox`；`TableHeavy/Light` → `grid`；四类图片 → `image`。
- 写侧不跨节点合并 anchors；不按 offset 去重（同 offset 多对象按 §5.1 稳定序各自落行）。

## 6. 富文本 / 纯文本节点文本

### 6.1 富文本节点（`syntax == "custom-colors"`）

- `node.txt` 由 `ct_format::render_node_markup(content)` 生成（`richtext-markup.md` §6）：输出 `<?xml version="1.0" encoding="UTF-8"?>\n<node><rich_text …>…</rich_text>…</node>`；属性顺序按 `TAG_PROPERTIES`；空值属性不写出；文本/属性转义按 §6.4。
- `render_node_markup` 只读取 `blocks/spans`；其 `anchors` 字段不参与渲染。B 可在调用前把 anchors 清空拷贝，或直接传 `content`（渲染器不读 anchors）。
- 块级 `justification`：`Block.justification = Some(j)` 时该块每个槽都写 `justification="<j>"`（含 `Some(Left)`）；`None` 不写该属性。
- `SpanStyle.link` 原始串原样回写，不做结构化重编码、不补 `http://`（`richtext-markup.md` §7.5）。

### 6.2 纯文本节点（`syntax != "custom-colors"`）

- `node.txt = content.plain_text()`（全部 block span 文本按阅读顺序拼接）；不包 XML 声明、不写 `<rich_text>` 槽。
- 即使模型纯文本节点的 spans 带风格（理论上的不变量越界），写侧仍只落纯文本拼接；风格信息不进入 `txt`。

### 6.3 空内容 / 空树

- 节点 `blocks` 空：富文本渲染输出带 XML 声明的空 `<node></node>`（`richtext-markup.md` §6.1）；纯文本写 `""`。
- 整棵树为空：六表全部建表但零行；`bookmark` 零行；可被 `load_ctb` 读回为空 `Document`。

### 6.4 文本转义与编码

- 节点 `name/tags/syntax`、codebox/grid/image 文本字段：SQLite TEXT 直接绑定 UTF-8 字节；XML 转义只作用于进入 markup 的内容（由 `render_node_markup` 负责）。
- `render_node_markup` 转义规则（冻结，`richtext-markup.md` §6.4）：文本节点 `&`→`&amp;`、`<`→`&lt;`、`>`→`&gt;`；属性值追加 `"`→`&quot;`，控制字符 `\n`→`&#10;`、`\r`→`&#13;`、`\t`→`&#9;`；其余 UTF-8 字符原样。
- 非 UTF-8 文本在模型层不存在（core 模型 `String` 为 UTF-8）；写侧不做编码恢复。

## 7. `bookmark` 行映射

- `document.bookmarks` 按模型顺序逐条写出；`sequence` 为 **全局 1-based 递增**（对齐上游 `_write_bookmarks_to_db`，[S] `ct_storage_sqlite.cc:706-716`）。
- `bookmark.node_id` 为 `Bookmark.node_id.raw()`；不强制目标节点存在（悬空书签保留，对齐读侧 `canonical-dump.md` §2.7 悬空 id 保留口径；R 决策：写侧不拒绝悬空书签）。
- `bookmark` 表先全量清空再插入（fresh 库天然为空；该清空语义仅在复用连接时相关）。
- 空书签列表 → 零行。

## 8. 事务、原子替换与失败语义

### 8.1 写入流程（冻结顺序）

1. **路径校验**：`path` 非空；父目录存在且为目录。父目录缺失 / 不是目录 / 路径非法 → `Io(ErrorKind::NotFound 或 InvalidInput)`。不自动创建父目录。
2. **临时文件**：在目标父目录内创建同目录临时文件（`tempfile` crate 或等价方案）；文件名不得覆盖用户文件，不得等于目标名；建议前缀 `.ctb-write-`、后缀 `.tmp`。
3. **打开连接**：以可写模式打开临时文件；不启用 WAL（保持默认 rollback journal）。
4. **事务**：`BEGIN IMMEDIATE`；在事务内建六表（§2）并按 §3–§7 写入全部行。
5. **提交**：`COMMIT`；提交失败 → `ROLLBACK` 并返回 `Sqlite` 错误。
6. **关闭与同步**：关闭连接；对临时文件执行 `fsync`（`sync_all`）；确保不存在 `-journal`/`-wal`/`-shm` 残留句柄。
7. **原子替换**：`rename` 临时文件 → 目标路径（同目录 rename 在 Linux 为原子替换；目标不存在则直接创建）。
8. **收尾**：rename 成功后临时名不再存在；释放句柄。

### 8.2 失败与清理契约

- 任何一步失败（路径校验、SQLite 打开/DDL/绑定/step/commit、渲染、IO、rename）：
  - 关闭连接；删除临时文件及其 journal/wal 残留；
  - **原目标文件字节保持不变**（尚未 rename 前目标未被触碰；rename 之后即成功路径）；
  - 返回对应 `CtbWriteError`，不 panic。
- 目标为只读文件、磁盘满、权限不足等 IO 错误 → `Io`；不回退到覆盖写、不删原文件。
- 不留下 `-journal`/`-wal`/`-shm` 文件影响目标；临时文件在失败路径必须清理（单测断言临时名与 journal 残留不存在）。

### 8.3 并发与权限边界

- `save_ctb` 不提供 advisory 文件锁；多进程同时写同一 `.ctb` 不在本任务范围（上游同样不跨进程互斥）。
- 不修改文件权限/属主；不读取或改写 `config.cfg`/备份文件（T2.5 范围）。
- 不实现加密、压缩、压缩包封装（T2.3 范围）；输出为裸 SQLite 文件字节流。

## 9. 错误矩阵

| 变体 | 典型触发 | 上游对应行为 | 备注 |
| --- | --- | --- | --- |
| `Io` | 父目录缺失/非目录；临时文件创建失败；fsync/rename 失败；只读位置；磁盘满 | 上游 `fs::`/`ofstream` 错误经 `std::runtime_error` 上报 | 携带 `io::ErrorKind` 上下文 |
| `Sqlite` | 连接打开失败；DDL/INSERT 失败；`BEGIN/COMMIT/ROLLBACK` 失败；绑定类型错误 | 上游 `ERR_SQLITE_PREPV2/STEP` | 含 rusqlite 原始消息 |
| `Markup` | 渲染器内部构造失败（当前 `render_node_markup` 不返回错误；保留变体以覆盖未来渲染错误） | — | 不吞 XML 构造异常 |
| `InvalidDocument` | 悬空共享 master；anchor `O_k > char_len()`；id 非法（≤0）；模型内无法持久化的字段；树不变量不一致 | 上游对损坏模型直接抛 `std::runtime_error` | 消息含节点 id/对象类别 |
| `Core` | 树遍历/模型操作返回 `CoreError`（重复 id、节点不存在等） | 上游树操作异常 | `#[from]` 透传 |

- 写侧不产出 `StorageError`（读侧错误枚举保持不变）；`CtbWriteError` 是独立类型。
- 所有错误在 `Display` 消息中可定位到表/节点 id/阶段，但不含整段正文。

## 10. 已知差异写侧处置（KD-01/02/04/05/06/07/08）

| 编号 | 差异摘要 | T2.1 写侧结论 | 登记位置 |
| --- | --- | --- | --- |
| KD-01 | 重复节点 id：上游自动重新分配 id；Rust 读侧 `DuplicateNodeId` | `.ctb` 模型层由 `NodeTree` 不变量保证 id 唯一，写侧按模型 id 原样输出，**不自动改号**。若传入文档出现重复 id（只能来自越界构造），`InvalidDocument` 拒绝，不静默重排。上游改号行为不在存储层复刻 | 本规格 §9；A0 复核 known-diffs |
| KD-02 | 空 `<table>`：上游 XML 解析阶段拒绝；Rust 读侧保留原文不拒绝 | `.ctb` 路径无 XML 表格解析层：`grid.txt` 保真写出；空文本表格作为一行落盘，不做结构校验。空表合法性校验归 T1.4/T2.4；产出坏库由 oracle 互读把关 | 本规格 §5.3；A0 复核 |
| KD-04 | `ImageEmbFile.file_name` 读侧保留原文、不调用 `sanitize_filename` | 写侧**原样绑定 `filename`**，存储层不做 basename/路径分隔符消毒；消毒责任仍在提取/导出/UI 落盘层（T3.x/T5.x） | 对齐 `ctb-schema.md` §6、`multifile-schema.md` §5 |
| KD-05 | `underline` 为 bool，仅承载 single；`double` 无法表达 | 写侧 `underline = true` → `underline="single"`；`double` 语义在 core v1.0 已丢失，写出不还原、不登记额外属性。往返只保证 single 保真 | 本规格 §6.1；`canonical-dump.md` §11.3 |
| KD-06 | `invisible` 为 bool，无法承载 `h1..h6` 折叠层级 | 写侧 `invisible = true` → `invisible="true"`；折叠层级值已在 core 丢失，不写出 `h1..h6` 属性 | 本规格 §6.1；`richtext-markup.md` §9.1 |
| KD-07 | `strikethrough` 上游 GUI 仅识别精确 `"true"`；Rust 解析额外接受 `"1"` | 写侧统一输出规范 token：`true` → `strikethrough="true"`；`false` → 省略该属性。不写出 `"1"` | 本规格 §6.1；`richtext-markup.md` §9.3 |
| KD-08 | 富文本属性落盘顺序：上游 `unordered_map` 哈希序；本规格固定 `TAG_PROPERTIES` 顺序 | 写侧按 `TAG_PROPERTIES` 顺序输出属性；以语义 IR 等价验收（D1），不要求与上游原件属性顺序逐字节相同 | 本规格 §6.1；`richtext-markup.md` §3.2/§9.3 |

补充备注：

- KD-03（非 UTF-8/坏 XML 恢复）：写侧输入模型已是 UTF-8 合法 IR，不涉及；坏 XML 由读侧/恢复任务负责。
- H-08（模型层不能区分 `master_id` NULL 与 0）：写侧统一写 `0`，见 §3.4。
- 本任务**不擅自扩展 `ct-core`**；core 模型无法表达的项（double underline、折叠层级、悬空 link 目标等）在规格/报告登记，交 A0 评估后续版本升级。

## 11. 测试向量与 oracle 互读策略

### 11.1 单测矩阵（B 阶段落地，命名 `ctb_write_*`）

**A. fixtures 往返（load → save → load 语义相等）**

| # | 向量 | 断言要点 |
| --- | --- | --- |
| A1 | `test_документ.ctb` load → save 临时路径 → load | 节点数/树序/书签一致；共享节点 `(10,0,4,5)`：无 node 行、`children.master_id=5`；node5 七锚点种类与归一化 offset；blob 字节/sha256；富文本节点 blocks/spans；时间戳按模型值 |
| A2 | `mimetype_ctb.ctb` load → save → load | 写出库为当前 schema（`children` 4 列、`image.time` INTEGER）；REAL 时间戳读侧截断后原值往返；无共享节点；锚点/embfile 保真 |
| A3 | 往返 canonical 投影 | `save(load(fixture))` 经 `canonical-dump` 投影，默认归一化时间戳后逐值相等（`--with-timestamps` 下 NULL/0 master_id 差异按 §3.4 备注豁免） |

**B. 合成文档（覆盖全部持久化类别）**

| # | 向量 | 断言要点 |
| --- | --- | --- |
| B1 | 单节点 codebox：全字段（syntax/width/height/三 bool/justification/文本含 Unicode 与换行） | 10 列一一对应；offset 逆变换正确 |
| B2 | 合成 grid：`TableHeavy` + `TableLight` 各一；`col_min/col_max`；`table.text` 含 `<?xml?>`/`col_widths`/结尾换行 | 6 列；`is_light` 仅存在于文本；文本逐字节保真 |
| B3 | 合成 image 四类：`ImagePng`（含 link）、`ImageAnchor`（Collapsed / Expanded / None 三态）、`ImageLatex`、`ImageEmbFile`（含 time） | 8 列填充符合 §5.4；`state:coll` 仅折叠态出现；blob 长度/字节；anchor/filename/link/time 空值正确 |
| B4 | 多锚点同节点：同 offset 多对象（codebox/grid/image 平票），验证 §5.1 排序 tie-break 与 raw offset `R=O+k` | 三表行序与逆变换值断言 |
| B5 | 共享节点：master + 两个 shared 引用；断言 shared 无 node 行、无锚点行；`children` 行 master_id 正确 | 主节点锚点只落一次 |
| B6 | 书签：多条书签 + 1 悬空书签；sequence 全局 1-based | `bookmark` 行号/sequence |
| B7 | 富文本节点：全 span 属性（weight/italic/underline/strike/scale/indent/family/foreground/background/invisible/link）+ 块 justification | 渲染 markup 解析往返相等；属性顺序按 `TAG_PROPERTIES`；实体转义 |
| B8 | 空文档：零节点、零书签；空内容节点；纯文本节点含中文/俄文/emoji | 六表存在、零行；`txt=""` |
| B9 | 位域向量：复用 fixture node4 向量（`is_ro=91`、`is_richtxt=133693447`）与 level 3/1/2 | 位域往返还原；rich 位由 syntax 派生 |
| B10 | 非法输入：悬空 master、anchor offset 超界、id ≤0 → 对应 `InvalidDocument`/`Core`，不 panic | 错误类型匹配 |

**C. 原子性与失败注入**

| # | 向量 | 断言要点 |
| --- | --- | --- |
| C1 | 目标目录只读 / 不可写 → `Io` 错误；原目标（若存在）字节不变 | 无残留临时文件/journal/wal |
| C2 | 父目录不存在 → 明确 `Io` 错误，不创建目录 | 不产生半成品文件 |
| C3 | 注入写入中途失败（如连接后续步骤可插拔失败点）→ 临时文件清理、原文件不变、无 `-journal/-wal/-shm` | 事务回滚语义 |
| C4 | 目标不存在时 save → 成功创建；二次 save 覆盖既有文件，旧字节被完整替换 | rename 路径 |

### 11.2 原始表行数/列语义断言

- 单测可用 `rusqlite` 直连写出库，断言：6 表存在；`PRAGMA table_info` 列名/顺序符合 §2；共享节点无 node 行；`has_codebox/has_table/has_image` 与锚点类别一致；`children.master_id` 非共享为 `0`。

### 11.3 oracle 互读（B 验收步骤 5）

**实测环境（A 阶段已冒烟验证，2026-12-27）**：

- 原版 CLI 已构建为 v1.7.4（`CherryTree 1.7.4`，runtime: GTK 3.24.33 / GLib 2.72.4 / GtkSourceView 4.8.3 / SQLite 3.37.2 / libxml2 20913）；封装脚本 `scripts/oracle/cherrytree.sh` 通过 `CT_ORACLE_BIN` 环境变量指定二进制路径（脚本默认 `out/oracle-src/build/cherrytree`）。
- `--help` 实测可用选项：`-x/--export_to_html_dir`、`-t/--export_to_txt_dir`、`-p/--export_to_pdf_dir`、`-w/--export_overwrite`、`-s/--export_single_file`、`-P/--password`（加密容器用，T2.3）。无 DISPLAY 时脚本经 `xvfb-run` 兜底。
- 冒烟结果（直接对既有 fixtures，不改动 fixtures）：

  | 向量 | 命令 | exit | 导出产物 |
  | --- | --- | --- | --- |
  | `test_документ.ctb` | `bash scripts/oracle/cherrytree.sh --export_to_html_dir <tmp> <fixture>` | 0 | 16+ 条目：`index.html`、逐节点 HTML、`images/5-1.png`、`images/5-2.png`、`EmbeddedFiles/5-йцукенгшщз.txt`、CSS/JS；总约 49050 字节 |
  | `mimetype_ctb.ctb`（旧 schema） | 同上 | 0 | 11 条目，逐节点 HTML + 资源 |

- 已知非致命告警：环境缺 `dvipng` 时 LaTeX 节点会报 `system(dvipng --version ...) returned 32512`，但导出流程仍 `exit 0`；该告警只影响 LaTeX 公式位图渲染，不阻断互读验收。B 阶段记录该告警但不计为失败。

**B 阶段验收**：

- 把 `test_документ.ctb` 往返写出的版本（含中文/俄文节点、图片/代码框/表格/共享节点/书签）落到临时目录，执行：

  ```bash
  bash scripts/oracle/cherrytree.sh --export_to_html_dir <tmp-out> <written.ctb>
  ```

- 验收：exit 0；导出文件非空、结构合理（节点/正文/资源齐全；嵌入文件与 PNG 出现在导出目录）；若原版非零退出或结构缺失，必须修复后放行。
- 同时记录：命令、stdout/stderr 摘要、exit code、导出条目清单；与 `load_ctb` 重读结果做语义对比。
- 互读不要求导出 HTML 与上游逐字节相同（D1 语义口径）。

### 11.4 既有门禁回归

- `cargo test -p ct-storage ctb_write --offline --locked`
- `cargo test -p ct-storage --offline --locked`
- `cargo run -p ct-testkit --offline --locked -- compare`（既有 10 fixtures 仍 exact）
- `cargo run -p ct-testkit --offline --locked -- compare --with-timestamps`
- `bash scripts/check.sh`

## 12. 给下游任务的接口约束

### 12.1 T2.3（加密容器与多文件写出）

- `save_ctb` 输出**自包含裸 SQLite 字节流**：无外部 blob 引用、无目录布局依赖；T2.3 可把该字节流作为 `.ctx` 内层 `.ctb` 直接 7z 封装，无需回查磁盘。
- 多文件 blob 外部化、`sha256sum` 命名、目录索引不属于 T2.1；T2.3 不得假设 `.ctb` 写出侧会做外部存储。
- 封装层失败不得回写内层临时文件；原子替换语义由 T2.3 按其容器层另证。

### 12.2 T2.4（往返属性测试）

- 往返等式：`load_ctb(save_ctb(load_ctb(file).document))` 的 canonical 投影与 `file` 真值在归一化（时间戳、blob 哈希、路径）后语义相等；已知豁免项仅限 §3.4（master_id NULL/0）与 §10 登记的信息损失。
- T2.4 proptest 生成的随机文档必须落在 core v1.0 可表达子集内；不可表达特征（double underline、折叠层级等）不得作为往返相等断言。
- 逆变换 `R_k = O_k + k` 是往返 offset 一致性的契约；T2.4 offset 差值断言以本规格 §5.1 为准。
- T2.4 复用本规格错误类型；不得依赖 `save_ctb` 的内部临时文件名。

### 12.3 T2.5（备份与恢复）

- `save_ctb` 本身不复制 `.before`/`~` 备份；备份快照必须在原子替换**之前**由 T2.5 从原目标文件取样。
- T2.5 不得依赖写侧临时文件残留作为恢复源；备份恢复触发条件、文件名规则对齐上游另立规格。

### 12.4 T1.7 / ct-testkit（truth 侧对齐）

- 写出库列名、列序、表名严格对齐 §2；truth 侧 `compare_ctb` 直查六表的口径不变。
- `has_*` 标志由锚点类别派生；T1.7 真值投影不得期望写出侧保留旧的不一致 flag。

## 13. 未决项与风险

1. **grid 文本保真 vs 重建**：本规格选择 `table.text` 原样落盘（保 exact 往返）；未来若需要由结构化模型重建表格 XML（T5.x 编辑器），再评估是否在存储层生成 `col_widths`/行列。
2. **悬空书签/悬空 master 口径**：书签保留、master 拒绝；两项都是 R 决策，若 oracle 或后续用例显示上游行为不同，走 `decisions.md` 流程修订。
3. **合成模型的变体/文本不一致**（TableLight 文本缺 `is_light="1"`）：当前保真保留；是否升级为 `InvalidDocument` 待 B 阶段合成用例验证后定。
4. **`image.time` 存储类**：写侧统一 INTEGER；旧 REAL 时间戳经读侧截断后往返为 i64，不保留小数秒。
5. **并发写**：本任务不提供文件锁；多进程并发保存不在 M2 范围。

## 14. 给 B 实现的注意事项

- 先冻结 `save_ctb`/`CtbWriteError`（§1），再实现 `write_ctb_tables` → 逆变换 → 三表装配 → 事务/rename 收尾。
- 位域一律复用 `NodeData` 编码方法，不手工移位；富文本位只从 `syntax` 派生。
- 富文本 `txt` 走 `render_node_markup`；纯文本 `txt` 走 `plain_text()`；不要把 anchors 写进 `node.txt`。
- 共享节点：children 行先行，node 行/锚点行跳过；锚点归属主节点。
- 临时文件必须同目录；commit 后先关连接再 fsync 再 rename；失败路径清理临时名与 journal/wal。
- 不修改 `read.rs`、ct-core、ct-format、fixtures、门禁脚本；不新增 baseline 外依赖。

## 15. 给 C 独立审查的要点

- API 签名/错误契约与 §1 一致；`CtbWriteError` 满足 `Send + Sync + 'static`，无 panic 路径。
- 六表 DDL、列序、类型与 §2 / 上游 `TABLE_*_CREATE` 逐字一致；INSERT 为位置绑定。
- 位域编码与 `core-model.md` §3.1 双向一致；rich 位不由风格位反推；`has_*` 派生正确。
- 逆变换公式 `R_k = O_k + k`、排序键（offset → codebox/grid/image 优先级 → 稳定序）正确；向量 B4/A1 可复算。
- 四类 image 列填充符合 §5.4；`state:coll` 仅折叠态；embfile filename 未消毒；Link 未持久化。
- 共享节点无 node 行、无重复锚点行；master_id 悬空被拒绝；`None` 写 `0` 而非 NULL。
- 事务边界：失败回滚、临时文件清理、原文件字节不变、无 journal/wal 残留；父目录缺失/非法路径有明确错误。
- KD-04/05/06/07/08 写侧处置与 §10 一致；未擅自改 ct-core；未越界改动禁止文件。
- fixtures 往返与 oracle 互读证据齐全；既有 10 fixtures compare 仍 exact。

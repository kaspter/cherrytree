# 加密容器与多文件写出规格（T2.3，v1.0，A 阶段冻结）

> 状态：**spec v1.0（A 阶段定稿，供 B 实现）**。本文件只冻结 `.ctx`/`.ctz` 加密容器打包与目录型多文件写出的契约、冻结 API、错误矩阵、依赖/离线结论、oracle 互读方案、测试矩阵与写域边界；不含实现代码。
> 上游基线：`giuspen/cherrytree` `master @ 1d4923ea`（v1.7.4 时代）。
> 关联规格：`crypt-container.md`（T1.5 读取契约）、`multifile-schema.md`（T1.6 读取契约）、`ctb-write.md`（T2.1 `.ctb` 写出）、`ctd-write.md`（T2.2 `.ctd` 写出）、`core-model.md`、`known-diffs.md`、`canonical-dump.md`。
> 基线：`reimpl @ 90027a2d`，已合入 T1.5/T1.6/T2.1/T2.2；T2.4（往返 CLI）、T2.5（备份）、T2.6（配置）不在本任务范围。

## 0. 范围、证据等级与边界

### 0.1 范围

- 输入：合法的 `ct_core::Document`（由 T1.2/T1.3/T1.6 读入或上层构造）。
- 输出 A：`.ctx`（内层 `.ctb` SQLite）/ `.ctz`（内层 `.ctd` XML）单条目 7z AES 加密容器，可被原版 `cherrytree` CLI 打开导出，可被 Rust `load_encrypted` 读回且语义相等（D1 口径，`acceptance.md`）。
- 输出 B：目录型多文件（`subnodes.lst` / `bookmarks.lst` / `<id>/node.xml` / sha256 命名外部 blob），可被原版 CLI 按目录路径打开导出，可被 Rust `load_multifile` 读回且语义相等。
- 复用：`.ctb` 字节流来自既有 `ctb::save_ctb`；`.ctd` XML 来自既有 `ctd::render_ctd`；节点 XML 槽/锚点/转义/校验口径复用 T2.2 的 `ctd` 写原语（同 crate 内 `pub(crate)` 项）。

### 0.2 不在范围

- 不修改 `crypt/read.rs`、`multifile/read.rs`、`ctb/**`、`ctd/**` 既有读取行为与错误契约。
- 不实现备份/`.before`/`~` 轮转、配置写入、往返 CLI、外部 7za/7z 子进程调用。
- 不扩展 `ct-core`/`ct-format`；不引入 baseline 外三方依赖；不引入 `unsafe`。
- 不做编码恢复、坏 XML sanitize、文件名消毒（KD-03/KD-04 边界）；不读系统时钟，时间戳按模型原值写出。

### 0.3 证据等级

| 标记 | 来源 |
| --- | --- |
| [S] | 上游源码（`git show master:src/ct/...`）：`ct_p7za_iface.cc`（`p7za_archive` 参数）、`ct_storage_control.cc`（`_package_file`、目录识别）、`ct_storage_multifile.cc`（`save_treestore`/`_nodes_to_multifile`/`save_blob`/`_write_bookmarks_to_disk`）、`ct_storage_xml.cc`（`node_to_xml` 多文件分支）、`ct_image.cc`（Png/Anchor/Latex/EmbFile `to_xml`）、`ct_const.h`（扩展名常量）、`ct_filesystem.cc`（`get_doc_encrypt_from_file_ext`） |
| [H] | 既有规格：`crypt-container.md`、`multifile-schema.md`、`ctb-write.md`、`ctd-write.md`、`known-diffs.md`、T2.3 任务卡 |
| [R] | 依赖源码/本地 cargo 缓存核查（`~/.cargo/registry`）、本规格推理 |
| [O] | 原版 oracle CLI 互读冒烟（2026-12-27，§5） |

### 0.4 取证命令

```bash
git show master:src/ct/ct_p7za_iface.cc | sed -n '57,90p'
git show master:src/ct/ct_storage_control.cc | sed -n '385,385p;558,585p'
git show master:src/ct/ct_storage_multifile.cc | sed -n '41,155p;327,355p;408,555p;560,577p'
git show master:src/ct/ct_image.cc | sed -n '139,163p;284,293p;442,449p;912,954p'
git show master:src/ct/ct_const.h | sed -n '37,40p'
```

## 1. 上游写出行为逐项核对

### 1.1 加密容器 `.ctx` / `.ctz`

| # | 上游行为 [S] | T2.3 冻结行为 |
| --- | --- | --- |
| 1.1.1 | 扩展名：`.ctx` = SQLite 加密、`.ctz` = XML 加密（`ct_const.h` `CTDOC_SQLITE_ENC`/`CTDOC_XML_ENC`；`ct_filesystem.cc::get_doc_encrypt_from_file_ext` 只认固定后缀） | 写出前按 ASCII 大小写不敏感识别 `.ctx`/`.ctz`；无扩展名或其他后缀 → `UnsupportedExtension`，在触碰文件系统前拒绝 |
| 1.1.2 | 保存时先在临时目录写出明文 `.ctb`/`.ctd`，再 `p7za_archive` 打包回容器（`ct_storage_control.cc` 保存链） | `.ctx` 内层字节 = `ctb::save_ctb` 落盘内容（经同目录临时 SQLite 文件写出后读回字节流）；`.ctz` 内层字节 = `ctd::render_ctd` 输出的 UTF-8 字节；归档内不出现明文临时文件名 |
| 1.1.3 | 归档命令：`7za a -p<passwd> -t7z -m0=LZMA2:d64k:fb32 -ms=8m -mmt=<并发> -mx=1`（`ct_p7za_iface.cc::p7za_archive`） | 7z 容器由 `sevenz-rust2 0.30.0` 纯 Rust 写出；压缩方法 LZMA2，字典 64 KiB（`d64k`）、nice length 32（`fb32`）、压缩级别 1（`mx=1`）；单条目使 `-ms=8m` 固实策略不产生实际效果；编码器单线程 |
| 1.1.4 | 上游未传 `-mhe=on`；三份 T1.5 fixture 实测为内容加密、头部未加密（`crypt-container.md` §3） | 归档头部**不加密**（`set_encrypt_header(false)`）：条目名/大小在无密码时可读；内容流 AES-256 加密。与上游自产容器一致，保证原版与 Rust 读侧双向可开 |
| 1.1.5 | AES-256-CBC + SHA-256 KDF；7-Zip 默认 `num_cycles_power=19`，随机 16 字节盐、随机 IV | `AesEncoderOptions::new(Password::from(password))`：盐随机、`num_cycles_power=19`、IV 随机；密码以 UTF-16LE 参与派生（`sevenz-rust2` 内部 `Password` 口径，与 T1.5 读侧对称） |
| 1.1.6 | 归档仅一个文档文件；`7za e` 解包后检查单文件与内层扩展名 | 归档恰好一个普通文件条目；条目名固定 `7zr.ctb`（`.ctx`）/ `7zr.ctd`（`.ctz`）；不写目录条目、不写额外条目、不写备注/注释流 |
| 1.1.7 | 密码经 `-p` 命令行传入；空密码在 UI 层重新提示，不进入打包 | 写 API 收到空字符串密码在序列化前拒绝（`EmptyPassword`），不创建归档文件；非空 Unicode 密码（俄文/中文/emoji）按 `&str` 原样交给 `Password::from`；API 不缓存、不落盘口令 |
| 1.1.8 | `_package_file` 先把旧目标改名暂存，打包失败则回拷旧文件（`ct_storage_control.cc:558-585`） | 本任务采用更严格的同目录临时文件 + 原子 rename：打包到目标旁临时文件，flush/sync 后 rename 覆盖；任何失败路径清理临时文件，**原目标字节保持不变**（§3.1） |
| 1.1.9 | 上游临时文件位于临时工作目录；条目名取自明文文件 basename | 归档条目名不取自磁盘临时文件名；固定为 §1.1.6 的 canonical 名字；条目名不含路径分隔符、不含 `..` |

### 1.2 多文件目录

| # | 上游行为 [S] | T2.3 冻结行为 |
| --- | --- | --- |
| 1.2.1 | 常量：`subnodes.lst` / `bookmarks.lst` / `node.xml` / `.before`（`ct_storage_multifile.cc:31-34`） | 目录布局与常量沿用 `multifile-schema.md` §1.1；`.before` 备份目录不在本任务创建 |
| 1.2.2 | 首次保存 `g_mkdir(dir_path, 0755)`（`save_treestore:53`）；节点目录 `g_mkdir(dir_path, 0755)`（`_nodes_to_multifile:416`） | 目录创建权限 0755（Unix）；文件权限取创建默认值，不显式 chmod/改属主；不写 mtime 特殊值 |
| 1.2.3 | 根 `subnodes.lst` 写入根级子 id 列表（`save_treestore:141-143`）；节点 `subnodes.lst` 仅在有子节点时写入（`_nodes_to_multifile:518-525`） | 根 `subnodes.lst` 始终写出（允许空内容 `""`）；非根节点仅在子节点非空时写 `subnodes.lst`；CSV 以 `,` 连接，顺序 = 模型兄弟顺序 |
| 1.2.4 | `_write_bookmarks_to_disk`：先删旧 `bookmarks.lst`，书签非空才写（`ct_storage_multifile.cc:327-335`） | 书签非空时写 `bookmarks.lst`（CSV，文件序）；空书签列表不写该文件；悬空书签 id 保留（对齐读侧 `multifile-schema.md` §2.2，不校验目标存在） |
| 1.2.5 | 每个节点目录内写 `node.xml`：独立 `<cherrytree><node …/></cherrytree>` 文档（`_nodes_to_multifile:436-451`） | 节点 XML 与 `.ctd` 单节点同形；节点属性、槽序列、锚点装配、offset 逆变换、转义/控制字符规则沿用 `ctd-write.md` §3/§4/§6；子节点不内联为该 `<node>` 的子元素，而落到独立子目录 |
| 1.2.6 | 共享节点：`node_to_xml` 共享分支不填 data/内容；上游 XML 中共享 `<node>` 只保留 `unique_id`/`master_id`（`ct_storage_xml.cc`；`.ctd` 侧见 `ctd-write.md` §3.3） | 共享非主节点的 `node.xml` 只写 `unique_id` 与 `master_id` 两个属性；不写富文本槽、不写锚点；其自有子节点仍落到对应子目录；不重复克隆主节点内容/子树到共享条目目录 |
| 1.2.7 | Png：`save_blob(rawBlob, multifile_dir, ".png")`，XML 写 `sha256sum` 属性（`ct_image.cc:160-161`） | `ImagePng` blob 落本节点目录 `<sha256>.png`；XML `encoded_png` 写 `sha256sum`，不写内联 base64 |
| 1.2.8 | EmbFile：sha256 方案下 `save_blob(rawBlob, dir, file_name.extension())`（`ct_image.cc:939-943`）；常量文件名方案由配置 `embfileMFNameOnDisk` 控制（本任务不实现） | `ImageEmbFile` blob 落 `<sha256><file_name 的扩展名>`（扩展名取自 `file_name` basename，保留原大小写；无扩展名时为裸哈希名）；XML 写 `sha256sum`；`filename` 属性仍为原始 `file_name`（KD-04，不在存储层消毒）；`time` 十进制原样写出 |
| 1.2.9 | Anchor / Latex：`to_xml` 忽略 `multifile_dir`，不落 blob（`ct_image.cc:284,442`） | `ImageAnchor`、`ImageLatex` 不写外部 blob；Latex 源码内联 XML 文本；Anchor 不写 blob/base64 |
| 1.2.10 | `save_blob`：先算 SHA-256；目标已是普通文件则跳过重写（内容寻址同名同义）；否则 `file_set_contents`（`ct_storage_multifile.cc:560-577`） | blob 文件名 = SHA-256(blob) 小写 hex；目标路径已是普通文件时跳过写盘；空 blob 允许：哈希为空字节摘要，落空文件（上游 `_checkNonEmptyRawBlob` 仅告警/兜底，不阻止；本任务对空 blob 不回退旧目录猜测） |
| 1.2.11 | 遍历顺序：`get_ct_iter_first` 起按树前序；兄弟顺序按模型（`save_treestore:77-95`） | 写出树前序；子节点顺序严格按 `children_of(parent)` 返回顺序；不做二级排序、不自动改号 |
| 1.2.12 | 增量更新：记录变更节点、清理无引用 blob、`_verify_update_hierarchy` 比对索引（`save_treestore:150-216`） | 本任务只做**全量新写**：在临时镜像目录内产出完整树，再原子切换到目标；不做原地增量更新、不清理既有目标内的旧 blob、不做层级回写比对 |
| 1.2.13 | 节点目录/ blob 安全：拒绝符号链接节点目录；blob 拒绝符号链接/非普通文件/canonical 越界（`ct_storage_multifile.cc:408-412`、`read_blob:584-598`；`ct_image.cc::is_safe_multifile_file`） | 写出侧：目标根路径不得是符号链接；节点目录名 = 十进制正整数 id，不接受 `..`、绝对路径、分隔符、符号；blob 只写在归属节点目录内，磁盘文件名不使用 `file_name` 原文 |
| 1.2.14 | 空文档：上游可创建空目录树 | 空文档（零节点、零书签）：根目录 + 空 `subnodes.lst`，无 `bookmarks.lst`、无节点目录；可被 `load_multifile` 读回为空 `Document` |
| 1.2.15 | 模型不产生 `SourCherry` 式 `PARSING ERROR` 坏节点（`multifile-schema.md` §5） | 写出侧不构造兜底坏节点、不写 `_BAD.xml`、不读备份目录 |

### 1.3 与既有读侧的互操作不变量

- 写出的 `.ctx` 必须满足 T1.5 读取契约：单普通文件条目、内层扩展名匹配、字节长度与 CRC 自洽；`load_encrypted` 读回后 `storage_kind` 被读侧标记为 `Ctx`/`Ctz`。
- 写出的目录必须满足 T1.6 读取契约：根 `subnodes.lst` 可读、节点目录层级正确、blob 命中 `multifile-schema.md` §4.2 候选规则、共享链可解析；`load_multifile` 读回后 `storage_kind == Some(MultiFile)`。
- 往返语义等价按 D1：canonical 投影在时间戳归一化后逐值相等；已知信息损失仅限 `known-diffs.md` 登记项（KD-05/06 等，§8）。

## 2. 冻结公开 API

### 2.1 模块与导出

- 模块：`ct_storage::crypt`（新增 `crypt/write.rs`，`crypt/mod.rs` 追加导出）；`ct_storage::multifile`（新增 `multifile/write.rs`，`multifile/mod.rs` 追加导出）。
- 既有读 API（`load_encrypted`/`extract_encrypted`/`load_multifile` 及 `CryptError`/`MultifileError`）签名、变体、语义保持不变；写侧错误使用独立新枚举，不复用、不扩展读侧错误类型。

### 2.2 函数签名（冻结）

```rust
/// Persist the document as an encrypted `.ctx` or `.ctz` single-entry 7z archive.
///
/// The inner plaintext is produced via `ctb::save_ctb` (`.ctx`) or
/// `ctd::render_ctd` (`.ctz`), compressed with LZMA2 and wrapped in an
/// AES-256 encrypted 7z container to `path`. The archive is written to a
/// same-directory temporary file and renamed atomically; on failure the
/// original target, if any, is left byte-identical and all temporary files
/// are removed.
pub fn save_encrypted(
    path: impl AsRef<Path>,
    document: &Document,
    password: &str,
) -> Result<(), CryptWriteError>;

/// Persist the document as a directory-based multi-file storage under `path`.
///
/// The whole tree is rendered into a sibling temporary directory and switched
/// in atomically; on failure the original target directory, if any, is left
/// untouched and the temporary directory is removed.
pub fn save_multifile(
    path: impl AsRef<Path>,
    document: &Document,
) -> Result<(), MultifileWriteError>;
```

- `path`：目标路径。`save_encrypted` 的父目录必须已存在且为目录；`save_multifile` 的父目录必须已存在且为目录；父目录缺失/非目录/非法路径组件 → `InvalidPath`。不自动创建父目录。
- `document`：不可变借用；写出过程不修改模型。
- `Ok(())` 仅在目标已包含完整、可被对应读侧打开的产物之后返回；中途错误不承诺半成品留在目标路径。
- 内部辅助（内层字节装配、7z 编码器装配、目录/索引/节点 XML/blob 装配、临时目录清理）不进公开 API；单测需要时放 `pub(crate)`。

### 2.3 错误类型（冻结）

#### 2.3.1 `CryptWriteError`

```rust
/// Errors raised while writing an encrypted `.ctx` / `.ctz` container.
#[derive(Debug, thiserror::Error)]
pub enum CryptWriteError {
    /// Target path is unusable: empty path, parent missing or not a directory,
    /// or illegal path component.
    #[error("invalid path {path}: {reason}")]
    InvalidPath { path: PathBuf, reason: String },

    /// The outer file extension is neither `.ctx` nor `.ctz`.
    #[error("unsupported encrypted container extension: {path}")]
    UnsupportedExtension { path: PathBuf },

    /// The supplied password is empty; upstream re-prompts interactively, but
    /// the storage API writes a container with exactly one explicit attempt.
    #[error("password must not be empty")]
    EmptyPassword,

    /// Filesystem / temporary-file / rename / sync failure.
    #[error("cannot write {path}: {source}")]
    Io { path: PathBuf, #[source] source: io::Error },

    /// Inner `.ctb` document serialization failed (`save_ctb`).
    #[error(transparent)]
    InnerCtb(#[from] CtbWriteError),

    /// Inner `.ctd` document serialization failed (`render_ctd`).
    #[error(transparent)]
    InnerCtd(#[from] CtdWriteError),

    /// 7z encoder / archive serialization failure.
    #[error("7z archive write error: {0}")]
    Archive(String),

    /// Document invariant that cannot be persisted (dangling master, cycle,
    /// illegal id, unsupported model element, size/limit violation).
    #[error("invalid document: {0}")]
    InvalidDocument(String),

    /// `ct-core` tree invariant failure propagated from the model.
    #[error(transparent)]
    Core(#[from] ct_core::CoreError),
}
```

#### 2.3.2 `MultifileWriteError`

```rust
/// Errors raised while writing a directory-based multi-file document.
#[derive(Debug, thiserror::Error)]
pub enum MultifileWriteError {
    /// Target path is unusable: empty path, parent missing or not a directory,
    /// target is a symbolic link, or illegal path component.
    #[error("invalid path {path}: {reason}")]
    InvalidPath { path: PathBuf, reason: String },

    /// Filesystem / directory / file / rename / cleanup failure.
    #[error("cannot write {path}: {source}")]
    Io { path: PathBuf, #[source] source: io::Error },

    /// Document invariant that cannot be persisted (illegal/duplicate id,
    /// unsupported model element, blob size/limit violation).
    #[error("invalid document: {0}")]
    InvalidDocument(String),

    /// Shared node references a master absent from the tree.
    #[error("shared node {node_id} references missing master {master_id}")]
    MissingMaster { node_id: i64, master_id: i64 },

    /// Shared-master inheritance contains a cycle (self-loop included).
    #[error("shared node master cycle involving node {0}")]
    SharedMasterCycle(i64),

    /// Anchor normalized offset exceeds the node's plain-text scalar length.
    #[error("node {node_id} anchor offset {offset} exceeds text length {text_len}")]
    InvalidAnchorOffset { node_id: i64, offset: usize, text_len: usize },

    /// Table payload has no `<row>`/`<cell>` (KD-02 write-side tightening).
    #[error("node {node_id} offset {offset} has invalid table: {reason}")]
    InvalidTable { node_id: i64, offset: usize, reason: String },

    /// Persisted-only model element reached the writer (transient `Link`,
    /// unknown future variant).
    #[error("unsupported model element: {0}")]
    Unsupported(String),

    /// Illegal XML 1.0 control character in text/attribute.
    #[error("node {node_id} contains illegal control character U+{codepoint:04X}")]
    InvalidControlChar { node_id: i64, codepoint: u32 },

    /// Node XML serialization failure carried over from the `.ctd` writer primitives.
    #[error(transparent)]
    Xml(#[from] CtdWriteError),

    /// `ct-core` tree invariant failure propagated from the model.
    #[error(transparent)]
    Core(#[from] ct_core::CoreError),
}
```

### 2.4 错误契约（两个枚举共同遵守）

- `Debug + Display + Error + Send + Sync + 'static`；`thiserror` 派生；`std::error::Error` 链可用。
- **不 panic**：所有索引、整数转换、序列化、整数到路径片段的转换对不可信输入不得 `unwrap`/`expect`/`panic!`；错误走上面变体。
- 不使用 `#[non_exhaustive]`；B 阶段若发现必须的新错误类别，先回 A0/A1 变更本规格，不擅自扩展。
- 错误消息只带节点 id / 路径 / 阶段等诊断上下文；不回显整段正文、blob 字节、口令内容。
- IO 错误保留 `#[source]` 链；路径按原始入参记录。

### 2.5 尺寸与资源上限

- 内层纯文档字节超过 `MAX_EXTRACTED_BYTES`（沿用 `crypt` 读侧常量 512 MiB）→ `InvalidDocument`（或 `Archive`，按实现位置归类）；写出前可先校验内层长度。
- 不在写出路径做 OOM 式无界缓冲；7z 编码器内存预算由 `sevenz-rust2` 默认约束；B 阶段在报告中记录编码器内存行为。

## 3. 写出流程契约

### 3.1 `save_encrypted` 流程（冻结顺序）

1. **路径与扩展名前置校验**：`container_kind_for_path` 同 T1.5 口径识别 `.ctx`/`.ctz`；不合法 → `UnsupportedExtension`（不触碰文件）。空密码 → `EmptyPassword`（不触碰文件）。
2. **内层纯文档**：
   - `.ctx`：在同目录 `NamedTempFile`（匿名临时文件，不采用归档条目名）调用 `ctb::save_ctb(temp.path(), document)`；关闭句柄后读回完整字节流作为内层 `.ctb` 字节。
   - `.ctz`：`ctd::render_ctd(document)` 得到 XML 字符串，取其 UTF-8 字节作为内层 `.ctd` 字节。
3. **7z 打包**：构造 `ArchiveWriter`（可写临时文件句柄；`ArchiveWriter::new` 需要可 seek 的句柄）：
   - `set_content_methods`：LZMA2 编码器（level 1、dict 64 KiB、nice_len 32、单线程）+ AES-256-SHA256 编码器（`AesEncoderOptions::new(Password::from(password))`，`num_cycles_power=19`，随机盐/IV）；方法配对以 `sevenz-rust2 0.30.0` 的 `EncoderConfiguration`/`EncoderMethod` 公开 API 为准。
   - `set_encrypt_header(false)`（头部不加密，§1.1.4）。
   - 单条目：`ArchiveEntry::new_file("7zr.ctb" | "7zr.ctd")`，读者为内层字节流；不添加目录条目/额外条目。
4. **落盘与原子替换**：归档字节先写目标旁临时文件（前缀 `.ctx-write-`/`.ctz-write-`，后缀 `.tmp`，同目录），`flush` + `sync_all`，`rename` 覆盖目标；目标不存在则直接创建。
5. **失败清理**：任一步失败 → 关闭句柄、删除临时文件与内层临时 SQLite 文件；原目标字节不变；返回对应 `CryptWriteError`。
6. 不把内层临时文件名、临时目录路径写入归档条目名；不保留任何临时句柄到返回后。

### 3.2 `save_multifile` 流程（冻结顺序）

1. **前置校验**：`path` 非空；父目录存在且为目录；目标路径本身不得是符号链接（`symlink_metadata`）；拒绝越界/非法组件。不自动创建父目录。
2. **文档校验**（与 `ctd-write.md` §7.1 同口径，先于碰磁盘）：节点 id 为正整数、树内无重复 id；共享链可解析（无缺失 master、无环）；锚点 offset 未越界；表格含有效 row/cell；无瞬态 `Link`/未知变体；无非法控制字符。
3. **临时镜像目录**：在目标父目录下创建兄弟临时目录（前缀 `.ct-mf-tmp-`，随机后缀）；全程在镜像内写出。
4. **树遍历与装配**（前序，§1.2.11）：
   - 根目录写 `subnodes.lst`（CSV，根级子 id；允许空内容）；书签非空写 `bookmarks.lst`。
   - 每个节点：创建 `<id>/` 目录；写 `node.xml`（§1.2.5/1.2.6）；按 §1.2.7–1.2.9 落外部 blob；子节点递归到子目录；非空节点写其 `subnodes.lst`。
   - blob 摘要：SHA-256 小写 hex；文件名 = 哈希 + 扩展名（Png `.png`；EmbFile 取 `file_name` 扩展名）；目标已是普通文件则跳过重写（内容寻址）。
5. **原子切换**：镜像完整写完后，处理既有目标：
   - 目标不存在：直接 `rename` 镜像目录到目标。
   - 目标存在且为目录：先把既有目录改名到兄弟备份位置，再 `rename` 镜像到目标；成功后删除既有目录；任一步失败 → 尽力把既有目录恢复回目标路径，删除残留镜像/备份，返回错误。
   - 目标存在但不是目录（普通文件/符号链接）：`InvalidPath`，不删除原文件。
6. **失败语义**：镜像阶段任何失败（mkdir、写 XML、写 blob、rename、fsync）→ 删除临时镜像目录；原目标不变；返回对应 `MultifileWriteError`。不写 `.before`、不写备份轮转、不写配置。
7. 不读取既有目标目录内的旧 blob/索引作为写入输入；全量由模型重建。

### 3.3 节点 XML 装配口径（复用 T2.2）

- 声明：`<?xml version="1.0" encoding="UTF-8"?>`，无 BOM，行尾 `\n`，两空格缩进（对齐 `ctd-write.md` §2.1）。
- 节点属性全集与省略规则沿用 `ctd-write.md` §3.2；共享节点 §3.3；富文本槽复用 `ctd::write_anchors::render_slots`；锚点装配顺序与 offset 逆变换 `raw = normalized + k` 沿用 `ctd-write.md` §4.3；转义/控制字符/base64 规则沿用 §6（多文件路径下 Png/EmbFile 不写 base64，blob 外置）。
- 多文件锚点序列化与 `.ctd` 的差异仅限：Png/EmbFile 以 `sha256sum` 属性替代内联 base64，blob 落盘到节点目录；Anchor/Latex 规则不变。
- 节点 XML 不内联子 `<node>`；子节点由目录层级表达。

### 3.4 路径安全细则

- 节点目录名由 `NodeId::raw()` 的十进制字符串产生；不接受 id 为非正整数。
- 磁盘 blob 文件名仅由哈希与固定扩展名组成；`EmbeddedFile.file_name` 不出现在任何磁盘路径中（KD-04）。
- 不对既有目标做符号链接跟随；临时目录/备份位置均在目标父目录内，不跨文件系统 rename。
- 写出侧不执行 `fs::canonicalize` 之外的路径猜测；不解析 `..` 为可写目标。

## 4. 依赖与离线可行性核查（A 阶段证据）

### 4.1 基线现状（`reimpl @ 90027a2d`）

- 根 `Cargo.toml` workspace 依赖：`sevenz-rust2 = { version = "=0.30.0", default-features = false, features = ["aes256"] }`；`sha2 = "=0.11.3"` 已登记为 workspace 依赖（当前仅 `ct-testkit` 直连）。
- `ct-storage/Cargo.toml` 当前直连：`base64`、`ct-core`、`ct-format`、`quick-xml`、`rusqlite`、`sevenz-rust2`、`tempfile`、`thiserror`；无 `sha2`。
- `Cargo.lock` 已含 `sevenz-rust2 0.30.0`、`lzma-rust2 0.27.0`、`sha2 0.11.3`、`aes 0.9.4`、`cbc 0.2.1`、`getrandom 0.4.4`、`crc32fast 1.5.6`。

### 4.2 需要的最小依赖/feature 变更（B 阶段允许）

| 位置 | 变更 | 理由 |
| --- | --- | --- |
| 根 `Cargo.toml` `[workspace.dependencies]` `sevenz-rust2` | features 追加 `"compress"`（即 `lzma-rust2/encoder`；`compress` 特征在 sevenz-rust2 0.30.0 中只启用该空特征，不引入新 crate） | 写出侧需要 LZMA2 编码器；`aes256` 特征保留 |
| `crates/ct-storage/Cargo.toml` | 追加 `sha2 = { workspace = true }` | 多文件 blob 的 SHA-256 摘要 |
| `Cargo.lock` | 仅新增 `ct-storage → sha2` 直连边；不新增 crate | 见 §4.3 实测 |

不引入 `brotli`/`bzip2`/`ppmd`/`zstd`/`lz4`/`deflate`/`util` 等其他 sevenz 可选特征；不引入 baseline 外任何三方 crate。

### 4.3 离线核查实测（2026-12-27，`CARGO_NET_OFFLINE=true`）

- `cargo metadata --offline --locked --format-version 1` → OK（基线可离线解析）。
- 临时在工作树按 §4.2 追加 `compress` 与 `sha2` 直连边后：`cargo check -p ct-storage --offline` → **Finished，EXIT=0**；编译链包含 `lzma-rust2 0.27.0`、`sevenz-rust2 0.30.0`、`sha2 0.11.3`、`aes 0.9.4`、`cbc 0.2.1`、`getrandom 0.4.4`。
- 对应 `Cargo.lock` diff：仅在 `ct-storage` 包依赖列表追加 `"sha2"` 一条边；无新包、无版本浮动。核查后已临时改动全部回滚，工作树恢复基线干净。
- 本地 `~/.cargo/registry` 缓存：`sevenz-rust2-0.30.0.crate`、`lzma-rust2-0.27.0.crate`、`sha2-0.11.3.crate`、`aes-0.9.4.crate`、`cbc-0.2.1.crate`、`getrandom-0.4.4.crate`、`crc32fast-1.5.6.crate` 均在缓存与解压源码树中。

### 4.4 R3 决策门结论

- **R3 未触发**：纯 Rust 侧 7z AES + LZMA2 编码器在离线环境可用，缓存依赖齐备；不需要外部 `7za`/`7z` 子进程，也不需要自造压缩实现。
- 回退条件（B 阶段若出现再走 R3）：`sevenz-rust2 0.30.0` 编码器产出的容器原版不认、或离线缓存缺编码器所需 crate、或编码器无法在 `#![forbid(unsafe_code)]` 下编译——立即停下报 A0/AH，记录候选与许可证，不绕过、不联网补依赖。

## 5. Oracle 互读方案（B 验收步骤 5）

### 5.1 环境

- 二进制：CherryTree 1.7.4（与上游基线同版本），路径 `/home/user/Doubao/chats/38461984709403650/cherrytree/out/oracle-src/build/cherrytree`；封装 `scripts/oracle/cherrytree.sh`，可用 `CT_ORACLE_BIN` 覆盖；无 `DISPLAY` 时自动 `xvfb-run` 兜底。
- 实测 `--help` 导出选项：`-x/--export_to_html_dir`、`-t/--export_to_txt_dir`、`-p/--export_to_pdf_dir`、`-w/--export_overwrite`、`-s/--export_single_file`、`-P/--password`；节点选择 `-i/--node-id`、`-n/--node`、`-a/--anchor`。
- 目录型文档识别：上游 `ct_storage_control.cc:385` 以 `fs::is_directory(_file_path)` 判定 `MultiFile`；CLI 把目录路径作为位置参数传入即可，无特殊选项。

### 5.2 冒烟证据（2026-12-27，对既有 fixtures，只读不改）

| 输入 | 命令 | exit | 产物 |
| --- | --- | --- | --- |
| `test_документ.ctz`（口令 `7zr`） | `cherrytree.sh --password 7zr --export_to_html_dir <tmp> --export_overwrite <fixture>` | 0 | 17 个导出文件 |
| `test_папка/`（多文件目录） | `cherrytree.sh --export_to_html_dir <tmp> --export_overwrite <fixture-dir>` | 0 | `<dir>_HTML/index.html`、逐节点 HTML、`images/5-1.png`、`images/5-2.png`、`EmbeddedFiles/5-йцукенгшщз.txt`、CSS/JS |

- 已知非致命告警：AT-SPI DBus 缺失、`config.cfg missing`；环境缺 `dvipng` 时 LaTeX 公式栅格化记 `system(dvipng …) returned 32512`，但导出进程仍 exit 0；LaTeX 位图缺失不计为互读失败（与 T2.1/T2.2 口径一致）。

### 5.3 B 阶段验收步骤

1. 取 fixture 往返写出样例（含中文/俄文节点、图片/代码框/表格/嵌入文件/LaTeX/共享节点/书签），经 `save_encrypted` 落 `.ctx`/`.ctz`、经 `save_multifile` 落目录。
2. 加密容器：
   ```bash
  CT_ORACLE_BIN=<bin> bash scripts/oracle/cherrytree.sh \
    --password <pwd> --export_to_html_dir <tmp-out> --export_overwrite <written.ctx|ctz>
   ```
   多文件目录：
   ```bash
  CT_ORACLE_BIN=<bin> bash scripts/oracle/cherrytree.sh \
    --export_to_html_dir <tmp-out> --export_overwrite <written-dir>
   ```
3. 验收：exit 0；导出目录非空、`index.html` 与节点/正文/图片/嵌入文件齐全；可辅证 `--export_to_txt_dir` 比对节点文本。记录命令、stdout/stderr 摘要、exit code、导出条目清单（文件数）到 `verify-T2.3.md`。
4. 原版拒绝（非零退出）或丢内容 → 修复后重验，不放行；两轮不过按 R3 决策门上报。
5. 互读不要求导出 HTML 与上游原件逐字节相同（D1 语义口径）；Rust 侧另用 `load_encrypted`/`load_multifile` 读回做语义等价断言。

## 6. 测试矩阵（B 阶段落地）

### 6.1 加密容器（`crypt_write_*`）

| # | 向量 | 断言要点 |
| --- | --- | --- |
| C1 | `test_документ.ctb` 模型 → `save_encrypted(.ctx)` → `load_encrypted` 读回 | 节点树/书签/共享节点/锚点/富文本/Blob 字节与模型语义相等；`storage_kind=Ctx` |
| C2 | `test_документ.ctd` 模型 → `save_encrypted(.ctz)` → `load_encrypted` 读回 | 同上；`storage_kind=Ctz`；内层 XML 字节与 `render_ctd` 一致 |
| C3 | 空文档 → `.ctx`/`.ctz` | 读回为空 `Document`；归档单条目；内层可解析 |
| C4 | Unicode 密码（俄文/中文/emoji/含空格） | 写出后同口令 `load_encrypted` 成功；往返字节语义相等 |
| C5 | 空密码 → `EmptyPassword` | 目标路径不存在/不产生半成品文件；不 panic |
| C6 | 未知扩展名（`.ctb`/`.ctd`/无后缀）→ `UnsupportedExtension` | 不触碰文件系统 |
| C7 | 目标父目录缺失/不可写 → `InvalidPath`/`Io` | 原目标（若存在）字节不变；无临时文件残留 |
| C8 | 原子替换：既有目标被完整覆盖；二次写出幂等 | 旧字节被替换；无 `.tmp`/内层临时文件残留 |
| C9 | 归档结构断言：恰好 1 普通文件条目；条目名 `7zr.ctb`/`7zr.ctd`；内层扩展名匹配；无目录条目 | 可用 sevenz reader 直连写出归档核对头信息 |
| C10 | 内层文档超过 512 MiB 上限 → 明确错误变体 | 不无限缓冲；不 panic |
| C11 | 失败注入：内层序列化失败/编码器失败/rename 失败 | 原目标不变；临时文件清理干净 |

### 6.2 多文件目录（`multifile_write_*`）

| # | 向量 | 断言要点 |
| --- | --- | --- |
| M1 | `test_папка` 模型 → `save_multifile` → `load_multifile` | 10 节点；前序 `1,2[3,6[8,9],7],4,10,5`；书签 `[1,2]`；共享 10↔5 内容克隆、`shared_master_id=Some(5)`；node5 七锚点类别/归一化 offset；两 blob 字节与磁盘哈希与模型一致 |
| M2 | 多层层级与兄弟顺序；共享 master 在前/在后（forward ref）、链式共享、共享节点带子节点 | 目录层级与索引顺序正确；共享节点目录无内容槽；子目录独立存在 |
| M3 | 书签：多条书签 + 悬空书签；空书签列表 | `bookmarks.lst` 保序/去重口径对齐读侧；空列表不写该文件 |
| M4 | 四类锚点全覆盖：CodeBox、TableHeavy/Light、ImagePng、ImageAnchor、ImageLatex、ImageEmbFile | blob 外置规则正确；Anchor/Latex 无 blob；Png `.png`；EmbFile 哈希 + 扩展名 |
| M5 | 空节点、空 blob、大 blob（大块 PNG/嵌入文件） | 空 blob 落空文件；大 blob 字节/摘要一致；不 OOM 式缓冲 |
| M6 | blob 去重：同节点目录内重复内容跳过重写；跨节点同内容按上游布局各自落本节点目录 | 文件数与内容符合 §1.2.10 |
| M7 | 路径安全：目标为符号链接 → `InvalidPath`；节点 id 非正/重复 → 错误；不产生 `..`/绝对路径条目；临时目录名不含用户可撞名模式 | 镜像目录在父目录内；无越界写入 |
| M8 | 原子替换：既有目录被完整替换；失败注入后原目录文件集合与字节不变；无临时镜像/备份残留 | 失败路径清理可枚举断言 |
| M9 | 空文档 → 目录 + 空 `subnodes.lst`，无书签/节点目录 | 读回为空 `Document` |
| M10 | 负向校验：悬空 master、共享环、锚点 offset 越界、空表、瞬态 `Link`、非法控制字符 → 对应错误变体 | 不 panic；消息带节点 id |
| M11 | 内嵌文件名含非 ASCII/多点/特殊字符：XML `filename` 原样保留；磁盘 blob 名不使用该名 | 读回 `file_name` 原文一致；blob 可按哈希命中 |

### 6.3 门禁回归

- `cargo test -p ct-storage crypt_write --offline --locked`
- `cargo test -p ct-storage multifile_write --offline --locked`
- `cargo test -p ct-storage --offline --locked`（既有 `crypt_read`/`multifile_read`/`ctb_write`/`ctd_write` 无回归）
- `cargo run -p ct-testkit --offline --locked -- compare`（既有 10 fixtures 仍 exact）
- `cargo run -p ct-testkit --offline --locked -- compare --with-timestamps`
- `bash scripts/check.sh`

## 7. 实现边界（B 阶段写域）

### 7.1 允许改动

- `crates/ct-storage/src/crypt/write.rs`（及 `crypt/mod.rs` 追加导出）
- `crates/ct-storage/src/multifile/write.rs`（及 `multifile/mod.rs` 追加导出）
- `crates/ct-storage/Cargo.toml`（仅 §4.2 列明的 `sha2` 直连边；不新增其他依赖）
- 根 `Cargo.toml`（仅 §4.2 的 `sevenz-rust2` `compress` 特征；不动其他 workspace 依赖）
- `Cargo.lock`（仅对应依赖/特征边）
- `docs/rust/plan/handoff/T2.3.md`、`docs/rust/reports/T2.3.md`、`docs/rust/reports/verify-T2.3.md`（B 阶段交付）

### 7.2 禁止改动

- `crypt/read.rs`、`multifile/read.rs` 既有读取行为与错误契约；`ctb/**`、`ctd/**` 写入器主体；`ct-core/**`、`ct-format/**`、`ct-testkit/**`；fixtures、`scripts/**`、`status.json`、`known-diffs.md`。
- 不实现备份/`.before`/轮转（T2.5）、配置写入（T2.6）、往返 CLI（T2.4）。
- 不引入 baseline 外三方依赖；不引入 `unsafe`；不调用外部 7z/7za 子进程。
- 节点 XML 装配优先复用同 crate 内 `pub(crate)` 原语（`render_slots`、`escape_text`、`escape_attr`、`check_control_char`）；若确需在 `ctd` 模块追加 `pub(crate)` 透传项，必须先经 A0 变更许可，不在 B 阶段擅自修改 `ctd/write.rs` 公开行为。

### 7.3 B 阶段步骤

1. 对齐本规格冻结 API 与错误枚举；先实现 `crypt/write.rs`（内层装配 → 7z 打包 → 原子落盘），再实现 `multifile/write.rs`（校验 → 临时镜像 → 索引/XML/blob → 原子切换）。
2. 按 §6.1/§6.2 补齐单测；先跑两个 filter 测试，再跑全量 `ct-storage`、ct-testkit compare、`check.sh`。
3. 按 §5.3 跑 oracle 互读并留存证据；通过后写 handoff/report/verify，英文 commit message 提交。
4. 每个验收命令预期 exit 0；失败升级：同根因 3 次或 AU 超 150% → blocked + 通知 A0。

## 8. 已知差异写侧处置

| 编号 | 差异 | T2.3 写侧结论 | 登记位置 |
| --- | --- | --- | --- |
| KD-11 | 归档条目布局：Rust 读侧要求单普通文件条目 | 写侧产出单条目容器；原版 CLI 互读验证；不产出目录/多条目归档 | 本规格 §1.1.6；`known-diffs.md` KD-11 结论保持 |
| KD-14 | 备份/恢复：上游 `.before`/`~` 轮转 | 写侧不创建备份目录、不做轮转；备份归 T2.5 | 本规格 §3.2/§7.2；KD-14 不变 |
| KD-18 | 无 `sha256sum` 的旧格式嵌入文件 | 写侧一律写 `sha256sum`（sha256 命名），不产出无哈希旧格式；不做按文件名的磁盘回查 | 本规格 §1.2.8；KD-18 不变 |
| KD-19 | 多文件写出此前未实现 | 本任务实现目录布局/索引/sha256 命名写出，与 T1.6 读侧互操作 | 本规格；KD-19 由 T2.3 关闭 |
| KD-04 | `file_name` 存储层不消毒 | 写侧 XML `filename` 原样；磁盘 blob 名仅用哈希+扩展名；消毒归提取/导出/UI 层 | 本规格 §1.2.8/§3.4 |
| KD-05/KD-06 | double underline / 折叠层级 core v1.0 不承载 | 写侧不伪造该信息；往返只保证 single/bool 保真 | 沿用 T2.1/T2.2 处置，不在本任务扩展 core |
| KD-01 | 重复节点 id：上游自动改号 | 写侧不自动改号；模型不变量保证唯一；越界重复 → `InvalidDocument`/`Core` | 沿用 T2.1/T2.2 口径 |
| KD-02 | 空表：上游读侧拒绝 | 写侧拒绝无 row/cell 的表 → `InvalidTable`（复用 T2.2 收紧口径） | 本规格 §2.3.2 |

## 9. 未决项与风险

1. **LZMA2 参数到编码器 API 的映射**：上游 `d64k/fb32/mx=1` 映射到 `Lzma2Options` level 1、dict 64 KiB、nice_len 32；最终以 sevenz-rust2 0.30.0 公开 API 可表达为准；压缩率/字典差异不影响互读（7z 解码器自描述参数）。风险低。
2. **头部加密选择**：本规格冻结头部不加密（对齐上游与三份 fixture）；若 sevenz-rust2 0.30.0 编码器无法关闭头部加密，按 R3 上报，不强行产出原版可能拒绝的容器。
3. **可 seek 句柄**：`ArchiveWriter::new` 需要 `Write + Seek`；`.ctx` 内层本就走临时 SQLite 文件；`.ctz` 可走临时文件或可 seek 内存游标，由 B 择一，失败语义不变。
4. **EmbFile 扩展名边界**：无扩展名、多点（`a.b.txt`）、非 ASCII 扩展名、空 `file_name` 的归类在 M11 用例覆盖；空 `file_name` 按模型不变量应不会出现，越界构造 → `Unsupported`/`InvalidDocument`。
5. **跨节点 blob 重复**：上游按节点目录各存一份；本规格沿用；若后续追求去重压缩，另立任务，不改本契约。
6. **并发写**：本任务不提供文件锁；多进程并发保存不在 M2 范围（对齐 T2.1 §8.3）。
7. **编码器内存/时间上限**：B 阶段在报告中记录大文档打包耗时与内存行为；不承诺并行压缩（编码器单线程）。

## 10. 给 C 独立审查的要点

- API 签名/错误枚举与 §2 冻结一致；`CryptWriteError`/`MultifileWriteError` 满足 `Send + Sync + 'static`，无 panic 路径；未新增公开项或新依赖/`unsafe`。
- 加密容器：扩展名识别前置；内层 `.ctb`/`.ctd` 来源正确；单条目、固定条目名；头部不加密；LZMA2/AES 参数对齐 §1.1；临时文件/原子替换/失败清理符合 §3.1；口令不落盘、不回显。
- 多文件：根/节点索引规则与 §1.2/§3.2 一致；共享节点只写引用不重复内容；blob 摘要/命名/去重/外置类别正确；节点 XML 与 `.ctd` 同形且不内联子节点；书签保序、悬空保留；临时镜像与原子切换失败不变更原目录。
- 校验顺序与错误变体覆盖 §6.1/§6.2 全部类别；既有读侧/ctb/ctd 写入器无回归；既有 10 fixtures compare 仍 exact。
- 依赖边严格符合 §4.2；离线构建可复现；oracle 证据（命令、exit、清单）留存于 verify-T2.3.md；KD-01/02/04/05/06/11/14/18/19 处置与 §8 一致。
- 写域合规：未改 `ct-core`/`ct-format`/读侧/fixtures/`scripts`/`status.json`/`known-diffs.md`；未 push。

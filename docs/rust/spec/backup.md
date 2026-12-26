# 备份与恢复规格（T2.5，v1.1，A 阶段冻结 + C 审查补充）

> 状态：**spec v1.1**（T2.5 A 阶段 2026-12-27；C 审查 M1–M5 收口补充）。本文件只冻结契约与规则，不含实现代码；B 阶段按本文件在 `crates/ct-storage/src/backup*.rs` 实现。
> **A0 复核登记（2026-12-27，C 审查 M3）**：v1.1 仅在 §2.2 新增公开常量 `MAX_KEEP`、在 §3.3 补保留数量上界、在 §2.3/§3.2 明确恢复槽位 basename 与目标文档绑定；未改既有函数签名、字段、错误变体，API 向后兼容。
> 上游基线：`giuspen/cherrytree` `master @ 1d4923ea`（v1.7.4 时代）；所有上游断言以仓库内 `git show master:src/ct/...` / `git grep master -- src/ct/...` 取证。
> 共享契约：模型字段以 `core-model.md` v1.0 为准；单文件写出原子落盘口径见 `ctb-write.md` §8 / `ctd-write.md` §8；多文件目录布局见 `multifile-schema.md`；已知差异处置见 `known-diffs.md`（**KD-14**：读路径不做备份搜索/不写盘）。本规格不修改 `ct-core`/`ct-format`/既有读侧与写侧契约。

## 0. 范围、证据等级与边界

### 0.1 范围

- 输入：已存在的文档文件（`.ctb` / `.ctd` / `.ctx` / `.ctz`）或多文件目录（`multifile-schema.md` 定义的目录树）；调用方传入的备份策略值对象 `BackupPolicy`。
- 输出：`ct-storage::backup` 模块内可复现的备份创建、列表、轮转、恢复原语；文件级字节复制（不做文档序列化快照）。
- 覆盖：上游触发条件与配置键取证、单文件/目录备份命名与轮转规则、原子恢复、错误矩阵、路径安全、测试矩阵、B 阶段写域与实现步骤。

### 0.2 不在本任务范围（边界）

- **不接入读路径**：`load_ctb` / `load_ctd` / `crypt::read` / `multifile::read` 不做备份搜索、不回写、不改名、不恢复历史备份（KD-14 冻结口径，§7）。
- **不实现上层触发策略**：自动保存定时器、保存前/退出前备份开关、`backup_copy` / `backup_num` / 自定义备份目录的配置持久化与 UI 接线属 T4.x / T5.x；本任务只提供无状态原语与策略值对象。
- 不实现 `.before` 工作目录与节点级 `.before.<uuid>.before` 暂存生命周期（归 T2.3 多文件写出器；本任务只提供目录级递归复制/轮转/恢复，§4.2）。
- 不做备份内容的重新解析校验（上游在 GUI 线程轮转前做完整性重解析；本任务仅记录字节大小，§3.6）。
- 不修改 `ctb/**`、`ctd/**`、`crypt/**`、`multifile/**` 既有读写实现与语义；不引入 `unsafe`；不引入 baseline 外三方依赖；不读取系统时钟。

### 0.3 证据与复现命令

| 标记 | 来源 |
| --- | --- |
| [S] | 上游 `src/ct/ct_storage_control.cc`（备份主流程 L377–472、后台轮转线程 L605–771）、`src/ct/ct_storage_control.h`（L63/L110）、`src/ct/ct_types.h`（L304–314 `CtBackupType`/`CtBackupEncryptData`）、`src/ct/ct_config.h`（L262–276 配置默认值）、`src/ct/ct_config.cc`（L448–452 持久化、L813–817 加载）、`src/ct/ct_storage_multifile.cc`（L34 常量、L395–473 节点级备份、L657–691 读侧恢复与 `_BAD.xml` 改名）、`src/ct/ct_const.h`（L202–203、L221 字符常量）、`src/ct/ct_main_win_file.cc`（L433–461 自动保存定时器） |
| [H] | `known-diffs.md` KD-14；`ctb-write.md` §8、`ctd-write.md` §8（原子落盘口径）；`multifile-schema.md` §5/§8.3；`acceptance.md` L0/L1 门禁 |
| [T] | fixtures 目录内无备份样例（`crates/ct-testkit/fixtures/` 无 `~` / `.before` / `_BAD` 条目）；oracle CLI 无保存/备份触发入口（§6.2），行为对照以源码静态核对 + 独立文件级探针为主 |

复现取证：

```bash
git show master:src/ct/ct_storage_control.cc | sed -n '171,213p;377,472p;605,771p'
git show master:src/ct/ct_storage_multifile.cc | sed -n '34p;395,473p;657,691p'
git show master:src/ct/ct_config.h | sed -n '262,276p'
git show master:src/ct/ct_types.h | sed -n '304,314p'
git show master:src/ct/ct_main_win_file.cc | sed -n '433,461p'
```

## 1. 上游研究结论（取证表）

### 1.1 触发条件与配置键

| 项 | 上游事实（源码依据） |
| --- | --- |
| 备份触发点 | 备份是 `CtStorageControl::save()` 的副作用，不独立成菜单项。保存入口：手动 `file_save`、自动保存定时器（`autosaveOn` / `autosaveMinutes`，默认开、1 分钟；`ct_main_win_file.cc` L433–461）、`save_as`、退出前保存（`autosaveOnQuit`）。 |
| 开关/数量 | `backupCopy`（默认 `true`）、`backupNum`（默认 `3`）；仅当 `backupCopy && backupNum > 0` 且文档类型非 MultiFile 才建主备份（`ct_storage_control.cc` L387）。配置键：`backup_copy`、`backup_num`、`enable_custom_backup_dir`、`custom_backup_dir`（`ct_config.cc` L448–452/L813–817）。 |
| 自定义备份目录 | `customBackupDirOn && !customBackupDir.empty()` 时启用；备份落在 `<custom_dir>/<路径净化子目录>/<隐藏名>~`；子目录由文档绝对路径把 `\`、`/`、`:`、`?` 替换为 `_` 得到（`ct_storage_control.cc` L177–195）。未启用时备份与文档同目录。 |
| 加密文档 | `.ctx`/`.ctz` 的旧版本以**旧加密容器**身份进入主备份；解压出的明文副本是临时文件，打包成功后删除（`ct_storage_control.cc` L439–458、L628–638）。备份流程不接触口令。 |
| 多文件目录 | 整树级不做文件备份；备份在节点（目录）级发生（`ct_storage_control.cc` L386 注释、`ct_storage_multifile.cc` L395–473）。 |

### 1.2 单文件备份生命周期（上游）

1. **暂存名**：`main_backup = <file_path><monotonic_timestamp><extension>`，即把单调时间戳夹在basename与扩展名之间（`ct_storage_control.cc` L383–385）。
2. **取旧版本**：SQLite 明文路径 `copy_file(source, main_backup)`；其余类型 `move_file(source, main_backup)`（L405–421）。
3. **写新版本**：`save_treestore` 写入目标（或解压临时副本）；写失败在 `catch` 中把主备份移回原文件（L468–472）。
4. **后台线程轮转**（`_backupEncryptThread`，L605–771）：轮转前对备份做完整性重解析（L617–626 解压副本、L657–666 主备份）；通过后把主备份移入轮转槽位。
5. **槽位命名**：首个槽位 `.{basename}~`，第二个 `.{basename}~~`，依次递加尾波浪号；槽位文件为隐藏文件（前导点，`ct_const.h` L202–203）。轮转时从最深槽位向浅槽位移位：槽位 `k-1` 存在则移到槽位 `k`（L678–692）；超出 `backupNum` 的最旧槽位被覆盖丢弃。`backupNum == 1` 时不移位，直接覆盖槽位 1。
6. **失败行为**：复制/移动失败抛 “You Have No Write Access”；轮转移位失败经 `errorsDEQueue` 上报错误对话框，不中断进程；备份目录创建失败记 error 日志并回退到同目录（L187–193）。
7. **权限/时间戳**：`copy_file` 沿用源文件模式位；目录创建 `g_mkdir` 权限 `0755`；上游不显式 fsync 备份文件，也不保留备份 mtime。

### 1.3 多文件目录备份生命周期（上游）

- 节点保存前把现有 `node.xml` 与 256sum 命名的内嵌文件移入工作目录 `.before`（`ct_storage_multifile.cc` L395–417）；新 XML 写出后回解析失败则从 `.before` 移回恢复（L445–466）。
- 成功后 `.before` 提升为暂存目录 `.before.<uuid>.before`（L469），再交后台线程轮转：文档目录旁的 `.{docdir}~` / `.{docdir}~~` … 目录内按节点子目录归档（L704–762）。
- 轮转目录缺失时递归复制 + 删除源目录作为 move 回退（`_copy_dir_recursive` / `_move_dir_with_fallback`，L38–73）。

### 1.4 读侧恢复（KD-14 对应上游行为，本任务不实现）

- 多文件节点 `node.xml` 解析失败时，上游遍历 `first_backup_dir` + `~`×b（`b = 0..99`）：命中存在的备份目录则解析其 `node.xml`；成功后把坏文件改名为 `{stem}_BAD.xml`，再把备份复制回原文件；连续 3 个槽位缺失即中止（`ct_storage_multifile.cc` L657–691）。
- 单文件 `.ctb` / `.ctd` / `.ctx` / `.ctz` 在本基线无读侧备份恢复代码（`git grep` 仅命中上述多文件路径）；`_BAD_ARC_` 是无效归档时解压路径的内存标记，不落盘改名（`ct_storage_control.cc` L36）。
- 本 Rust 复刻读路径**不做**上述任何动作（§7）。

### 1.5 上游与本实现的差异及理由

| # | 上游 | 本实现 | 理由 |
| --- | --- | --- | --- |
| D1 | 策略与 `CtConfig`/`CtMainWin` 耦合，`save()` 内部按配置建备份 | `ct-storage` 只提供无状态原语；策略由调用方以 `BackupPolicy` 传入 | 配置持久化/定时器/UI 接线属 T4.x/T5.x；存储层保持可单测、可复用，不反向依赖配置层 |
| D2 | 非 SQLite 路径 `move_file` 把源文件移走，写入期间原路径短暂缺席 | 原语**复制**源字节，永不删除源文件；目标替换由 `save_ctb`/`save_ctd` 的原子落盘负责 | 备份原语不得销毁源；复制语义在崩溃/中断后可恢复，原子性由既有写出器的临时文件 + fsync + rename 保证 |
| D3 | 暂存名带单调微秒时间戳 | 暂存文件用 `tempfile` crate 在备份目录内生成，不读系统时钟 | 与 T2.1/T2.2 “不读取系统时钟” 口径一致；轮转在同一次调用内完成，无需时间戳去重 |
| D4 | 轮转前在 GUI 线程重解析备份做完整性校验 | 原语只记录字节大小；不在本任务做重解析 | 重解析依赖各格式 loader，属集成层职责；校验顺序与失败处置在 T4.x 接线时定（§3.6） |
| D5 | 备份/恢复随保存流程隐式发生 | 备份、列表、轮转、恢复均为显式调用的独立 API | 与 KD-14 只读加载口径一致；上层需要 “保存前备份” 时显式编排，不在存储层偷偷触发 |
| D6 | Snap 构建下主备份前缀为 `_{basename}~`（`ct_storage_control.cc` L205–207） | 不实现 Snap 特殊前缀 | 本复刻不构建 Snap 包；该分支属打包环境特例 |

## 2. 冻结公开 API

### 2.1 模块与导出

- 模块：`ct_storage::backup`；`crates/ct-storage/src/lib.rs` 仅追加 `pub mod backup;`，既有 `pub mod crypt/ctb/ctd/multifile;` 保持不变。
- 依赖：复用 `crates/ct-storage/Cargo.toml` 既有 `tempfile`、`thiserror`；**不新增三方依赖**。`sha2` 已在 workspace 基线，本任务不引入；若后续做备份哈希校验再启用。
- 内部辅助（路径净化、槽位名拼装、递归复制、临时文件清理）不进公开 API；需单测访问时放 `pub(crate)`。

### 2.2 策略与记录类型（冻结）

```rust
/// Backup retention/location policy, mirroring upstream config keys
/// `backup_copy`, `backup_num`, `enable_custom_backup_dir`, `custom_backup_dir`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackupPolicy {
    /// Retained backup slots; upstream `backup_num` (default 3). `0` disables backup.
    pub keep: u32,
    /// Optional backup directory; upstream `custom_backup_dir`. `None` = source parent dir.
    pub backup_dir: Option<PathBuf>,
}

impl BackupPolicy {
    /// Upstream default: keep 3 slots, backup next to the document.
    pub const DEFAULT_KEEP: u32 = 3;
    /// Retention ceiling accepted by the primitives (v1.1 supplement, §3.3).
    pub const MAX_KEEP: u32 = 255;
    pub fn disabled() -> Self;
    pub fn with_keep(keep: u32, backup_dir: Option<PathBuf>) -> Self;
}

/// What a backup entry holds at the filesystem level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackupKind {
    /// Single document file: .ctb / .ctd / .ctx / .ctz.
    File,
    /// Multifile document directory (node-tree level snapshot).
    Directory,
}

/// One discovered backup slot, newest first when listed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackupRecord {
    /// Absolute/normalized path to the backup file or directory.
    pub path: PathBuf,
    pub kind: BackupKind,
    /// Slot number 1 = newest.
    pub slot: u32,
    /// Basename of the backed-up source, for correlation only.
    pub source_name: String,
    /// Byte size (file) or entry count (directory) observed at list time.
    pub size: u64,
}
```

### 2.3 函数签名（冻结）

```rust
/// Back up `source` (a document file or multifile directory) under the policy.
///
/// Copies source bytes into a fresh staging entry in the backup location, then
/// rotates existing slots and moves the staging entry into slot 1. Returns
/// `Ok(None)` when `policy.keep == 0` (disabled) without touching the
/// filesystem. On failure the source and every existing backup are left
/// byte/directory-identical; the staging entry is removed.
pub fn create_backup(
    source: impl AsRef<Path>,
    policy: &BackupPolicy,
) -> Result<Option<BackupRecord>, BackupError>;

/// List the slots belonging to the document at `document_path`, newest first.
/// Only regular files/directories matching the slot naming scheme are returned;
/// symlinks, unrelated hidden entries and staging temp files are excluded
/// (a symlink backup is rejected later by `restore_backup` with `InvalidBackup`).
pub fn list_backups(
    document_path: impl AsRef<Path>,
    policy: &BackupPolicy,
) -> Result<Vec<BackupRecord>, BackupError>;

/// Shift existing slots: slot `k-1` moves to slot `k` (overwriting the
/// destination), for `k = keep..=2`. Public for tests and future save-flow
/// orchestration; `create_backup` calls it internally.
pub fn rotate_backups(
    document_path: impl AsRef<Path>,
    policy: &BackupPolicy,
) -> Result<(), BackupError>;

/// Restore `backup` over `target` atomically.
///
/// The backup is validated (regular entry, not a symlink, located in the
/// resolved backup directory, and its slot basename matches the target
/// document basename per §3.2), then copied to a same-directory temporary
/// entry, synchronized, and renamed over `target`. On failure the
/// pre-existing target (if any) is left byte-identical and the staging entry
/// is removed. This call never renames the bad target to `_BAD.xml` and never
/// searches the backup location on its own (KD-14).
pub fn restore_backup(
    target: impl AsRef<Path>,
    backup: impl AsRef<Path>,
    policy: &BackupPolicy,
) -> Result<(), BackupError>;
```

### 2.4 错误类型契约（冻结）

```rust
#[derive(Debug, thiserror::Error)]
pub enum BackupError {
    /// Filesystem failure while copying, moving, listing, syncing or renaming.
    #[error("cannot access {path}: {source}")]
    Io { path: PathBuf, #[source] source: io::Error },

    /// Path unusable: empty path, illegal component (`..`), parent missing, or illegal symlink position.
    #[error("invalid path {path}: {reason}")]
    InvalidPath { path: PathBuf, reason: String },

    /// Source does not exist on disk.
    #[error("source not found: {0}")]
    SourceNotFound(PathBuf),

    /// Source path is a symbolic link (rejected to avoid escaping the source tree).
    #[error("source is a symbolic link: {0}")]
    SourceIsSymlink(PathBuf),

    /// Requested backup entry does not exist or is not a regular file/directory.
    #[error("backup not found: {0}")]
    BackupNotFound(PathBuf),

    /// Backup entry is a symbolic link or otherwise does not match a valid slot entry.
    #[error("invalid backup entry: {0}")]
    InvalidBackup(PathBuf),

    /// Restore target is a symbolic link (refused; target must be a plain path).
    #[error("restore target is a symbolic link: {0}")]
    TargetIsSymlink(PathBuf),

    /// Policy disabled (`keep == 0`) and the caller still asked for an explicit restore slot.
    #[error("backup policy disabled")]
    Disabled,
}
```

契约要求：

- `BackupError: Debug + Display + Error + Send + Sync + 'static`；`thiserror` 派生；不 `panic!`、不在不可信输入路径上 `unwrap`/`expect`。
- IO 错误保留 `#[source]` 链；路径按原始入参记录；错误消息只带诊断用路径/短原因，不回读文件内容。
- 不新增其他公开错误变体；B 阶段若发现必须的新错误类别，先回 A0/A1 变更本规格，不擅自扩展。

## 3. 行为契约

### 3.1 路径解析

- 入参相对路径相对当前工作目录解析；不展开环境变量、不展开主目录、不展开 `~`（上游 `customBackupDir` 的展开由 GLib 完成，本复刻不做）。
- 拒绝含 `..` 组件的路径；拒绝空路径；源、目标、备份目录的父目录必须存在且为目录。
- 源必须是普通文件或普通目录；符号链接一律拒绝（`SourceIsSymlink` / `InvalidBackup` / `TargetIsSymlink`）。
- 备份目录解析：
  - `policy.backup_dir == None`：备份位置 = 源路径父目录。
  - `policy.backup_dir == Some(dir)`：子目录 = 源绝对路径把 `\`、`/`、`:`、`?` 替换为 `_`；备份位置 = `dir.join(子目录)`（对齐上游 L177–195）；`dir` 必须存在且为目录。

### 3.2 命名规则（冻结，对齐上游）

- 单文件槽位文件名：`.{source_name}` + `~` 重复 `slot` 次。例：`note.ctd` → 槽 1 `.note.ctd~`、槽 2 `.note.ctd~~`。
- 目录槽位：槽位目录名 `.{source_name}~`、`.{source_name}~~` …，目录内为被备份目录的完整内容（递归复制）。
- 恢复绑定时：槽位 basename 必须与目标文档 basename 一致（`.{target_basename}~` 方案）；属于另一文档的槽位（如 `.other.ctd~` 恢复到 `note.ctd`）按 `InvalidBackup` 拒绝。
- 暂存条目：`tempfile` 在备份目录内生成（前缀 `.ct-backup-`，后缀 `.tmp` / 临时目录），轮转后移入槽位；暂存名不进入 `list_backups` 结果。
- 不使用 `.bak`、`.before`、`_BAD.xml` 作为槽位后缀；`.before.<uuid>.before` 仅出现在 T2.3 节点级流程（§4.2）。

### 3.3 轮转与保留

- `create_backup` 顺序：暂存复制 → `rotate_backups` → 暂存条目移入槽 1。
- 移位方向：槽 `k-1` → 槽 `k`（`k` 从 `keep` 到 2）；目标已存在则覆盖；超出 `keep` 的最旧槽位丢弃。
- `keep == 0`：`create_backup` 返回 `Ok(None)`，不创建、不移位、不删除任何既有文件。
- `keep == 1`：不移位；槽 1 被新备份直接覆盖。
- 保留数量上界（v1.1 补充）：`keep > MAX_KEEP`（255）在四个公开入口（`create_backup`/`list_backups`/`rotate_backups`/`restore_backup`）在碰盘前返回既有 `InvalidPath`，不新增错误变体。理由：上游 `backupNum` 为 `int`（默认 3），槽位名尾波浪号串与轮转循环随 `keep` 线性增长；255 是远高于任何现实保留策略的保守上界，避免无界波浪号串分配与超长轮转循环。`keep == 0` 仍合法（禁用），不受此上界影响。
- 轮转只按槽位命名（尾波浪号计数）判定新旧，不读取 mtime；列表排序 = 槽位号升序（新→旧）。

### 3.4 失败语义

- 源不存在 → `SourceNotFound`；源不可读/备份目录不可写/复制或改名失败 → 对应 `Io`；路径非法 → `InvalidPath`。
- 备份创建过程中任一失败：删除暂存条目，源与既有备份保持不变；不回滚既有槽位以外的任何文件。
- 恢复过程中任一失败：删除临时条目，目标文件/目录字节保持原状；不删除目标、不改名、不触碰其他槽位。
- 空文件允许备份（记录 `size == 0`）；目录允许为空目录。

### 3.5 并发与幂等

- 模块内不持有锁；调用方负责串行化。并发 `create_backup` 可能在槽位移位上竞争，规格不承诺跨调用互斥。
- 同一策略重复调用是幂等的：每次调用把当前源快照放入槽 1，历史快照按 §3.3 顺延；重复调用不产生额外隐藏条目。

### 3.6 备份内容与校验

- 文件备份：`std::fs::copy` 字节级复制，保留源文件模式位；目录备份：递归复制普通文件与子目录，目录权限 `0755`（对齐上游 `g_mkdir 0755`）。
- 本任务不重新解析备份内容；`BackupRecord.size` 仅为列表时观测到的字节数/条目数。完整性重解析、损坏备份拒绝、恢复后 reload 校验归集成层（T4.x 保存流程编排），届时按各格式 loader 接口接入。

### 3.7 加密容器

- `.ctx` / `.ctz` 备份即容器文件本身的字节复制；原语不接收口令、不解压、不解密。解压临时副本的生命周期属 T2.3/保存流程，不在本模块。

## 4. 与既有写路径的集成点

### 4.1 单文件（`.ctb` / `.ctd`）

- 未来保存流程（T4.x）可编排为：`create_backup(source, policy)` → `save_ctb`/`save_ctd` 原子落盘 → 失败时由集成层调用 `restore_backup` 回滚。本任务不提供 `save_with_backup` 封装；是否在 ct-storage 暴露该组合函数由 T4.x 评估。
- `save_ctb`/`save_ctd` 自身仍按各自规格做临时文件 + fsync + rename，不调用本模块轮转，不在写出器内写 `~`/`.before` 文件。

### 4.2 多文件目录（T2.3 对接）

- 目录级 `BackupKind::Directory` 复用同一套槽位命名与轮转；节点级 `.before` 工作目录、`.before.<uuid>.before` 暂存、节点子目录归档归 T2.3 写出器编排，本模块只提供目录递归复制/槽位移位/恢复原语。
- T2.3 接入时不得要求本模块改动读路径；节点 `.before` 恢复仅在写出失败的进程内回滚中使用。

### 4.3 读路径冻结声明

- 本模块不被 `ctb::read` / `ctd::read` / `crypt::read` / `multifile::read` 引用；不导出 “自动恢复” 入口；不产生 `_BAD.xml` 改名行为（KD-14 保持）。

## 5. 测试矩阵（B 阶段）

### 5.1 单元测试（独立临时目录，不依赖系统时钟）

| # | 场景 | 断言 |
| --- | --- | --- |
| 1 | 首次文件备份 | 槽 1 存在；字节与源逐字节相等；`record.slot == 1`、`kind == File`、`size` 与源一致 |
| 2 | 二次备份轮转 | 旧槽 1 进入槽 2；新快照在槽 1；`list_backups` 顺序为 1→2 |
| 3 | 保留数量上限（keep=3，连续 4 次） | 仅槽 1/2/3 存在；最旧快照被丢弃；槽位号与内容对应正确 |
| 4 | keep=1 | 槽 1 被直接覆盖；无槽 2 |
| 5 | keep=0 | `create_backup` 返回 `Ok(None)`；目录内无任何备份条目 |
| 6 | 空文件备份/恢复 | 备份 `size == 0`；恢复后目标为空文件，字节相等 |
| 7 | 恢复成功 | 目标被备份内容原子替换；两路径字节/目录树相等 |
| 8 | 恢复失败目标不变 | 只读父目录 / 备份为符号链接 / 备份缺失 → 返回对应错误；目标字节原状；临时条目已清理 |
| 9 | 路径安全 | 含 `..` 组件、空路径、源符号链接、目标符号链接、备份符号链接、备份位于策略目录之外 → 对应错误变体；不产生越界写入 |
| 10 | 自定义备份目录 | `backup_dir` 生效时条目落在 `<dir>/<净化子目录>/` 下；子目录净化（`\ / : ?` → `_`）逐字断言 |
| 11 | 目录备份（multifile 探针） | 多层子目录 + 普通文件递归复制完整；恢复覆盖目标后目录树一致 |
| 12 | 列表过滤 | 无关隐藏文件、目录、符号链接、暂存 `.tmp` 条目不进结果；合法槽位全收录且排序正确 |
| 13 | 重复调用幂等 | 连续两次 `create_backup` 后槽位数不增长；槽 1 为最新快照 |
| 14 | 既有写路径不回归 | 既有 ct-testkit 10 fixtures 全量 `compare` 仍 exact、0 差异；读侧测试无改动 |

### 5.2 验收命令（预期 exit 0）

```bash
export PATH="$HOME/.cargo/bin:$PATH" CARGO_NET_OFFLINE=true
cargo test -p ct-storage backup --offline --locked
cargo test -p ct-storage --offline --locked
cargo run -p ct-testkit --offline --locked -- compare
bash scripts/check.sh
```

### 5.3 Oracle / 上游证据方案

- 上游 CLI 仅提供打开/导出/导入选项，无头模式无法触发保存与备份（`ct_app.cc` 选项矩阵）；本任务以上游源码静态核对（§1 取证表）+ 本地独立文件级探针（§5.1 命名/轮转/恢复逐字断言）为证据。
- 残余风险：未在运行的 GUI 中捕获一次真实备份目录/文件清单；上游后台线程的完整性重解析与加密副本临时清理行为未做运行期对照。若 T4.x 取得可运行 oracle 保存流程，应补一次真实目录/命名对照记录。

## 6. B 阶段写域与实现步骤

### 6.1 允许改动的文件

- `crates/ct-storage/src/backup.rs`（或 `crates/ct-storage/src/backup/` 模块目录）
- `crates/ct-storage/src/lib.rs`：仅追加 `pub mod backup;`
- `crates/ct-storage/tests/backup*.rs`（如需集成式场景测试）
- `docs/rust/spec/backup.md`（本文件）、`docs/rust/plan/handoff/T2.5.md`、`docs/rust/reports/T2.5.md`、`docs/rust/reports/verify-T2.5.md`

### 6.2 禁止改动

- `ctb/**`、`ctd/**`、`crypt/**`、`multifile/**` 既有读写实现与语义；`ct-core/**`、`ct-format/**`、`ct-testkit/**`；fixtures、`scripts/**`、`status.json`、`known-diffs.md`、`Cargo.toml`/`Cargo.lock`。
- 不引入 `unsafe`；不引入 baseline 外三方依赖；不读取环境变量/系统时钟；不在读路径恢复备份；不实现 UI 自动保存策略。

### 6.3 实现步骤

1. 按 §2 冻结签名落地 `BackupPolicy` / `BackupKind` / `BackupRecord` / `BackupError` 与四个公开函数；路径净化、槽位名拼装、递归复制/清理为 `pub(crate)` 辅助。
2. 实现备份目录解析与命名（§3.1/§3.2）、轮转移位（§3.3）、原子恢复（§3.4）。
3. 按 §5.1 落单元测试；临时目录用 `tempfile`；不依赖 mtime/时钟。
4. 跑 §5.2 验收命令；记录 oracle 对照结论与残余风险到 `reports/T2.5.md` / `verify-T2.5.md`。
5. 写 handoff：给 T2.3（目录备份对接）、T4.x（保存流程编排与完整性重解析）、T5.x（配置/定时器接线）的接口建议与边界。

## 7. 已知差异登记（KD-14 处置）

| 编号 | 上游行为 | 本任务处置 |
| --- | --- | --- |
| KD-14 | 解析失败后遍历 `.before`/`~` 槽位（最多 100 次），命中则复制回原文件并把坏文件改名 `_BAD.xml` | **读路径保持冻结**：Rust 加载器不搜索备份、不写盘、不改名。本模块仅提供显式 `restore_backup`；自动恢复/坏文件改名由未来上层任务在集成层评估，不在 ct-storage 读路径内引入 |

## 8. 开放项（移交后续任务，不在本任务决定）

- 保存流程内 “备份 → 写新版本 → 失败回滚” 的编排封装函数归属与签名（T4.x）。
- 备份完整性重解析（复用 `load_ctb`/`load_ctd`/`multifile` 加载器）的接入点、失败是否丢弃损坏槽位（T4.x）。
- 配置键 `backup_copy`/`backup_num`/`enable_custom_backup_dir`/`custom_backup_dir` 的持久化与 UI 暴露（T2.6 配置读写 + T5.x）。
- 备份压缩/打包、备份最大年龄/大小上限：上游本基线未提供；如需引入，另立规格并登记新差异。

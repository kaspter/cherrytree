# T2.5 验证记录（本地门禁 + 规格对照 + 上游静态取证 + 残余风险/C 审查要点）

- 结论：**本地 PASS，待 C 独立复核**（无 BLOCKER/MAJOR 预判；25 个备份单测全绿，ct-storage 全量 117 passed，10 fixtures compare exact 0 diff，`check.sh` 全绿）
- 被验分支：`agent/T2.5`（基线 `reimpl` @ `90027a2d`；A 规格提交 `76dc5824`；代码/docs 提交见本批次收尾）
- 复核方式：当前工作树，`--offline --locked`，`CARGO_NET_OFFLINE=true`；cargo/rustc 1.101.0；复核日期 2026-12-27
- 复核范围：`crates/ct-storage/src/backup.rs`、`crates/ct-storage/src/lib.rs`；未改 `ctb/**`、`ctd/**`、`crypt/**`、`multifile/**`、`ct-core/**`、`ct-format/**`、`ct-testkit/**`、fixtures、`scripts/**`、`status.json`、`known-diffs.md`、`Cargo.toml`/`Cargo.lock`。

## 1. 写域与合规

- `git status --short`（代码提交前）：`M crates/ct-storage/src/lib.rs`（+1 行 `pub mod backup;`）、`?? crates/ct-storage/src/backup.rs`；无其他改动。
- 生产依赖：复用 `tempfile`、`thiserror`（既有基线）；无 baseline 外三方依赖；`sha2` 未引入（规格 §2.1）。
- `unsafe`：crate root `#![forbid(unsafe_code)]` 既有生效；unsafe 守卫通过，无 `unsafe`/`no_mangle`。
- 未读取系统时钟；未读环境变量/不展开 `~`/主目录；未做文件名消毒（KD-04 归落盘层）；未改读取器/既有写出器语义。

## 2. 必跑验收（offline + locked）

| # | 命令 | exit | 结果 |
| --- | --- | --- | --- |
| 1 | `cargo test -p ct-storage backup --offline --locked` | 0 | **25 passed, 0 failed, 0 ignored**（92 filtered out） |
| 2 | `cargo test -p ct-storage --offline --locked` | 0 | **117 passed, 0 failed**（基线 92 + 新增 25；读侧/ctb/ctd/crypt/multifile 无回归） |
| 3 | `cargo run -p ct-testkit --offline --locked -- compare` | 0 | `schema_version=1`、`fixture_count=10`、`exact=true`、`difference_count=0` |
| 4 | `bash scripts/check.sh` | 0 | `[check] all checks passed`：依赖守卫 OK、unsafe 守卫 OK、fmt `--check` OK、clippy `-D warnings` OK、全 workspace 测试绿 |

### 2.1 实测输出摘录

```
test backup::tests::keep3_drops_oldest_after_four_backups ... ok
test backup::tests::restore_over_existing_non_empty_directory ... ok
test backup::tests::restore_symlink_target_rejected ... ok
test backup::tests::restore_success_replaces_target_bytes ... ok
test backup::tests::sanitize_replaces_path_separators_and_colon ... ok
test backup::tests::restore_to_nonexistent_target_succeeds ... ok
test backup::tests::source_symlink_rejected ... ok
test backup::tests::second_backup_rotates_old_slot1_into_slot2 ... ok
test result: ok. 25 passed; 0 failed; 0 ignored; 0 measured; 92 filtered out
```

```
test result: ok. 117 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

```
"schema_version": 1,
"fixture_count": 10,
"exact": true,
"difference_count": 0,
```

```
[check] dependency guard ... dependency guard OK
[check] unsafe guard ... unsafe guard OK
[check] cargo fmt --check
[check] cargo clippy -D warnings
[check] cargo test --workspace
[check] all checks passed
```

## 3. 规格 / 实现对照抽查

| 检查项 | 规格（backup.md） | 实现位置 | 实测 |
| --- | --- | --- | --- |
| 模块导出 | §2.1：`ct_storage::backup`；`lib.rs` 仅追加 `pub mod backup;` | `lib.rs`；`backup.rs` | 既有 `crypt/ctb/ctd/multifile` 导出不变 |
| 策略类型 | §2.2：`keep: u32`、`backup_dir: Option<PathBuf>`、`DEFAULT_KEEP=3`、`disabled()`、`with_keep(..)` | `BackupPolicy` | 字段/常量/方法签名一致；派生 `Debug/Clone/PartialEq/Eq` |
| 记录类型 | §2.2：`BackupRecord{path,kind,slot,source_name,size}`；`BackupKind{File,Directory}` | 同上 | 字段类型一致；目录 `size` = 递归条目数 |
| 错误变体 | §2.4：八变体；`Io` 带 `#[source]`；`Send+Sync+'static`；不 panic | `BackupError` | 变体一一对应；thiserror；无新增公开变体 |
| 禁用语义 | §3.3：`keep == 0` 不创建/不移位/不删除 | `create_backup` 早返 `Ok(None)`；`rotate_backups` 空操作；`restore_backup` → `Disabled` | 单测 `keep0_returns_none_and_touches_nothing`、`restore_disabled_policy_rejected` |
| 路径安全 | §3.1：空路径/`..` 拒绝；父目录存在且为目录；symlink 三类拒绝 | `resolve_input`/`validate_dir_parent`/`reject_symlink` | `..`/空/源/目标/备份 symlink/越界位置均落到对应变体 |
| 备份位置 | §3.1：`None`=父目录；`Some(dir)`=净化子目录；`dir` 必须存在为目录 | `resolve_backup_location` | 净化 `\ / : ?` → `_`；缺失子目录创建；自定义目录单测逐字断言 |
| 槽位命名 | §3.2：`.{source_name}~`×slot；暂存 `.ct-backup-`/`.tmp` | `slot_name`/`parse_slot`/`parse_slot_generic` | 列表/轮转/恢复共用命名；暂存不进结果 |
| 轮转 | §3.3：`k-1 → k` 深槽向浅槽；覆盖目标；`keep==1` 不移位；不读 mtime | `rotate_backups`/`move_entry` | keep=1/2/3 边界单测；目录移位失败回退递归复制+删源 |
| 复制内容 | §3.6：文件字节复制保留模式位；目录递归复制；0755 口径；symlink 拒绝 | `stage_file`/`stage_directory`/`copy_recursive` | 模式位保留；目录内 symlink → `InvalidBackup`；空文件/空目录放行 |
| 原子恢复 | §3.4：临时条目 → sync_all → rename；失败保目标、清暂存；不搜索/不改名 | `restore_file`/`restore_directory`/`replace_entry` | 成功替换字节/目录树；只读父目录/缺失/symlink 失败保原文件；无 `.tmp` 残留 |
| 列表过滤 | §3.2/§3.5：普通文件/目录、匹配命名；排除 symlink/隐藏无关/暂存；槽位升序 | `list_backups` | 过滤单测覆盖隐藏文件/目录/symlink/`.ct-backup-*.tmp` |
| 读路径冻结 | §4.3/KD-14：不被 loader 引用；不产 `_BAD.xml`；不自动恢复 | 模块边界 | `grep` 读侧无 `backup` 引用；恢复仅显式 API |

## 4. 上游静态取证（[S]，`master @ 1d4923ea`，本工作树 `git show master:...`）

- 配置默认值（`src/ct/ct_config.h` L272–275）：`bool backupCopy{true}; int backupNum{3}; bool customBackupDirOn{false}; std::string customBackupDir{""};`。
- 自定义目录净化（`src/ct/ct_storage_control.cc` L177–195）：`hash_dir = file_or_dir_path; for str in {"\\","/",":","?"} hash_dir = str::replace(hash_dir, str, "_"); first_backup_dir = Glib::build_filename(customBackupDir, hash_dir);`，`make_directory_with_parents()`。
- 主备份触发（同文件 L387）：`const bool need_main_backup = CtDocType::MultiFile != doc_type and _pCtConfig->backupCopy and _pCtConfig->backupNum > 0;`。
- 暂存名（L383–385）：`str_timestamp = std::to_string(g_get_monotonic_time()); main_backup = _file_path + timestamp + extension;`。
- 轮转（L676–692）：`if (backupNum >= 2)` 从最深槽位 `move_file` 到下一槽位；`backupNum == 1` 不移位；最后 `move_file(main_backup, first_backup_file_or_dir)`。
- 槽位字符常量（`src/ct/ct_const.h` L202–203/L221）：`CHAR_DOT{"."}`、`CHAR_TILDE{"~"}`。
- 多文件节点级备份（`src/ct/ct_storage_multifile.cc` L395–417）：保存前把 `node.xml` 与 256sum 内嵌文件移入 `.before`；整树级不做文件备份。
- 读侧恢复（同文件 L657–691）：遍历 `~` 槽位、命中复制回原文件并把坏文件改名 `{stem}_BAD.xml`；本复刻读路径不做（KD-14）。
- Oracle 运行期对照：上游 CLI 仅提供打开/导出/导入选项，无头模式不触发保存/备份（规格 §5.3）；本任务行为对照以源码静态核对 + 独立文件级探针为准。

## 5. 已知差异处置复核（KD-14）

- KD-14：上游解析失败后遍历 `.before`/`~` 槽位（最多 100 次）、复制回原文件并改 `_BAD.xml`；本复刻读路径保持冻结——loader 不搜索备份、不写盘、不改名。本模块仅提供显式 `restore_backup`；自动恢复/坏文件改名由未来上层在集成层评估，未在 ct-storage 读路径引入。
- 未改 `known-diffs.md`；M1 登记条目无需在本任务更新结论。

## 6. 残余风险（交 C 复核重点）

1. **目录级原子替换的 POSIX 边界**：文件恢复为临时文件 + `sync_all` + `rename`，原子语义明确。目录恢复先把备份树复制到同目录临时目录，再 rename 覆盖目标；既有非空目录阻塞 rename 时走「aside 暂存 → 目标 aside → 暂存入位；失败回滚 aside 回目标」的交换路径。极端故障（aside 阶段系统掉电）目标可能短暂缺席；POSIX 无目录级无条件原子替换原语。建议 T4.x 集成时按目录文档重要性评估是否需要双写/校验。
2. **故障注入未覆盖**：rename/sync/复制的系统级失败未做故障注入；失败清理依赖 tempfile crate drop 语义，仅以只读父目录/缺失/symlink 负向用例与成功往返间接覆盖。
3. **完整性重解析缺位**：原语不重新解析备份内容（D4）；损坏备份当前可被恢复，是否拒绝损坏槽位归 T4.x 接入 loader 后定。
4. **槽位命名泛化校验**：恢复时按通用槽位形状（`.` + 非空名 + 尾 `~`）校验并核对备份父目录位于策略备份目录内；未把槽位 basename 与目标文档 basename 做强绑定（API 显式传入备份路径，调用方负责选择槽位）。
5. **并发**：模块内不持锁，并发 `create_backup` 可能在槽位移位上竞争（§3.5 已冻结口径）；调用方负责串行化。
6. **目录 `size` 口径**：为递归条目数（文件+子目录，不含根目录），非上游语义（上游不记录备份大小）；后续如需字节总量/哈希另立规格。
7. **运行期 oracle 缺位**：未在运行的 GUI 中捕获真实备份目录/文件清单；上游后台线程重解析与加密副本临时清理行为未做运行期对照。T4.x 取得可运行 oracle 保存流程后应补一次真实目录/命名对照。
8. **权限位**：文件复制沿用源文件模式位；目录权限按 0755 口径创建；未保留备份 mtime（对齐上游不显式 fsync 备份、不保留 mtime 的口径）。

## 7. 给 C1/C2 的审查要点

- **API 冻结一致性**：`BackupPolicy`/`BackupKind`/`BackupRecord`/`BackupError` 字段、方法签名、错误变体是否与 `backup.md` §2.2/§2.3/§2.4 逐字一致；有无多余公开类型/变体/字段；`BackupError` 是否满足 `Debug + Display + Error + Send + Sync + 'static`；`#[source]` 链是否保留。
- **路径安全**：空路径、`..` 组件、相对路径解析、父目录存在性、三类 symlink 拒绝、备份目录越界校验；自定义目录净化字符集是否恰好 `\ / : ?`；有无路径拼接越界/符号链接跟随。
- **轮转正确性**：`keep=0/1/2/3` 边界；深槽向浅槽移位方向；覆盖语义；超 `keep` 最旧槽丢弃；目录移位失败回退（递归复制+删源）是否会留下半截目标；不依赖 mtime。
- **原子性与失败清理**：文件/目录恢复的临时条目目录、flush/sync_all/rename 顺序；失败路径是否保证原目标字节/目录树不变、暂存 `.tmp` 无残留；aside 交换路径回滚是否充分。
- **复制语义**：文件模式位保留；目录递归复制是否拒目录内 symlink；空文件/空目录放行；目录内特殊文件（fifo/socket）是否被拒。
- **边界冻结**：读侧无 `backup` 引用；无 `_BAD.xml` 改名；不搜索备份目录；不读时钟/环境变量/主目录；无 `unsafe`；无新三方依赖；`Cargo.toml`/`Cargo.lock` 未变。
- **测试独立性**：tempdir 隔离、无固定路径/时钟/mtime 依赖；负向用例断言的错误变体与字段是否正确；25 个单测是否覆盖 §5.1 全部场景。
- **写域隔离**：`git diff` 仅含 `backup.rs` 与 `lib.rs` 一行；未触碰 ctb/ctd/crypt/multifile/ct-core/ct-format/ct-testkit/fixtures/脚本/状态文件。

## 8. 独立 C 复核结论（A0 回填）

- 待回填。

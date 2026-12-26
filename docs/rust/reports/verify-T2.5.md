# T2.5 验证记录（本地门禁 + 规格对照 + 上游静态取证 + 残余风险/C 审查要点）

- 结论：**C 审查 PASS with minors；M1–M5 已收口**（33 个备份单测全绿，ct-storage 全量 125 passed，10 fixtures compare exact 0 diff，`check.sh` 全绿）
- 被验分支：`agent/T2.5`（基线 `reimpl` @ `90027a2d`；A 规格提交 `76dc5824`；规格 v1.1 补充；代码/docs 提交见本批次收尾）
- 复核方式：当前工作树，`--offline --locked`，`CARGO_NET_OFFLINE=true`；cargo/rustc 1.101.0；复核日期 2026-12-27
- 复核范围：`crates/ct-storage/src/backup.rs`、`crates/ct-storage/src/lib.rs`、`docs/rust/spec/backup.md`（v1.1）；未改 `ctb/**`、`ctd/**`、`crypt/**`、`multifile/**`、`ct-core/**`、`ct-format/**`、`ct-testkit/**`、fixtures、`scripts/**`、`status.json`、`known-diffs.md`、`Cargo.toml`/`Cargo.lock`。
- C 独立审查报告：`/tmp/ct-t25-c-review.md`（PASS with minors；M1–M5 §7.2，O1–O10 §7.3）。

## 1. 写域与合规

- 生产依赖：复用 `tempfile`、`thiserror`（既有基线）；无 baseline 外三方依赖；`sha2` 未引入（规格 §2.1）。
- `unsafe`：crate root `#![forbid(unsafe_code)]` 既有生效；unsafe 守卫通过，无 `unsafe`/`no_mangle`。
- 未读取系统时钟；未读环境变量/不展开 `~`/主目录；未做文件名消毒（KD-04 归落盘层）；未改读取器/既有写出器语义。
- 规格变更：v1.1 仅新增公开常量 `MAX_KEEP`、补保留上界与恢复 basename 绑定说明；未改既有函数签名、字段、错误变体（A0 复核登记，`backup.md` 头部）。

## 2. 必跑验收（offline + locked）

| # | 命令 | exit | 结果 |
| --- | --- | --- | --- |
| 1 | `cargo test -p ct-storage backup --offline --locked` | 0 | **33 passed, 0 failed, 0 ignored**（92 filtered out） |
| 2 | `cargo test -p ct-storage --offline --locked` | 0 | **125 passed, 0 failed**（基线 92 + 新增 33；读侧/ctb/ctd/crypt/multifile 无回归） |
| 3 | `cargo run -p ct-testkit --offline --locked -- compare` | 0 | `schema_version=1`、`fixture_count=10`、`exact=true`、`difference_count=0` |
| 4 | `bash scripts/check.sh` | 0 | `[check] all checks passed`：依赖守卫 OK、unsafe 守卫 OK、fmt `--check` OK、clippy `-D warnings` OK、全 workspace 测试绿 |

### 2.1 实测输出摘录

```
test backup::tests::keep3_drops_oldest_after_four_backups ... ok
test backup::tests::restore_over_existing_non_empty_directory ... ok
test backup::tests::restore_slot_belonging_to_another_document_rejected ... ok
test backup::tests::directory_symlink_children_rejected_without_traversal ... ok
test backup::tests::rotation_failure_leaves_source_slot_and_no_staging ... ok
test backup::tests::keep_above_max_rejected_before_touching_disk ... ok
test backup::tests::custom_backup_dir_regular_file_rejected ... ok
test result: ok. 33 passed; 0 failed; 0 ignored; 0 measured; 92 filtered out
```

```
test result: ok. 125 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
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
| 策略类型 | §2.2：`keep: u32`、`backup_dir: Option<PathBuf>`、`DEFAULT_KEEP=3`、`MAX_KEEP=255`、`disabled()`、`with_keep(..)` | `BackupPolicy` | 字段/常量/方法签名一致；派生 `Debug/Clone/PartialEq/Eq` |
| 记录类型 | §2.2：`BackupRecord{path,kind,slot,source_name,size}`；`BackupKind{File,Directory}` | 同上 | 字段类型一致；目录 `size` = 递归条目数 |
| 错误变体 | §2.4：八变体；`Io` 带 `#[source]`；`Send+Sync+'static`；不 panic | `BackupError` | 变体一一对应；thiserror；无新增公开变体 |
| 禁用语义 | §3.3：`keep == 0` 不创建/不移位/不删除；`keep > MAX_KEEP` 碰盘前拒绝 | `create_backup` 早返 `Ok(None)`；`list/rotate/restore` 入口 `validate_keep`；`restore_backup` → `Disabled` | 单测 `keep0_returns_none_and_touches_nothing`、`keep_above_max_rejected_before_touching_disk`、`keep_at_max_accepted_and_zero_stays_disabled`、`restore_disabled_policy_rejected` |
| 路径安全 | §3.1：空路径/`..` 拒绝；父目录存在且为目录；symlink 三类拒绝 | `resolve_input`/`validate_is_existing_dir`/`reject_symlink` | `..`/空/源/目标/备份 symlink/越界位置均落到对应变体；backup_dir 负向用例 reason 标注 “backup directory”（M5） |
| 备份位置 | §3.1：`None`=父目录；`Some(dir)`=净化子目录；`dir` 必须存在为目录 | `resolve_backup_location` | 净化 `\ / : ?` → `_`；缺失子目录创建；自定义目录单测逐字断言 |
| 槽位命名 | §3.2：`.{source_name}~`×slot；暂存 `.ct-backup-`/`.tmp`；恢复 basename 绑定目标文档 | `slot_name`/`parse_slot` | 列表/轮转/恢复共用命名；异名槽位 `InvalidBackup`（M2）；暂存不进结果 |
| 轮转 | §3.3：`k-1 → k` 深槽向浅槽；覆盖目标；`keep==1` 不移位；不读 mtime；回退暂存先行 | `rotate_backups`/`move_entry` | keep=1/2/3 边界单测；目录移位暂存复制 + aside 交换回滚，失败不丢旧槽位（M4） |
| 复制内容 | §3.6：文件字节复制保留模式位；目录递归复制；0755 口径；symlink 拒绝 | `stage_file`/`stage_directory`/`copy_recursive` | `symlink_metadata` 显式拒绝目录内 symlink（M1）；模式位保留；空文件/空目录放行 |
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
- 未改 `known-diffs.md`。

## 6. 残余风险与 OBS 登记（对照 C 报告 §7.3）

| 编号 | OBS 内容 | 状态 |
| --- | --- | --- |
| O1 | aside 交换回滚残余：目标→aside 与暂存→目标之间掉电，目标可能短暂缺席；回滚 rename 失败残留 aside 临时目录。POSIX 无目录级无条件原子替换原语 | **保留登记**。T4.x 集成时按目录文档重要性评估双写/校验；本任务不引入目录级双写。 |
| O2 | 不做备份完整性重解析（D4 设计）：损坏备份当前可被恢复 | **保留登记**。是否拒绝损坏槽位归 T4.x 接入 loader 后定。 |
| O3 | `parse_slot_generic` 宽松形状校验 | **已关闭**（M2）：通用宽松解析函数删除，恢复严格绑定目标 basename。 |
| O4 | 净化子目录碰撞：不同绝对路径可能净化到同一子目录（如 `/a/b` 与 `/a\b`） | **保留登记**。继承上游 L177–195 行为，碰撞口径与上游一致。 |
| O5 | 非 UTF-8 文件名：`basename` `to_str` 为 None → `InvalidPath`；上游可接受，轻微兼容缺口 | **保留登记**。本任务不做 OsStr 级命名支持。 |
| O6 | 目录 `size` 口径：递归条目数（文件+子目录，不含根），非字节总量 | **保留登记**。如需字节总量/哈希另立规格。 |
| O7 | mtime 不保留：与上游一致（不显式保留备份 mtime）；恢复保留模式位但不设 mtime | **保留登记**。 |
| O8 | 并发/TOCTOU：模块内不持锁，并发 `create_backup` 可能在槽位移位上竞争；校验与 rename 之间存在 TOCTOU 窗口 | **保留登记**。规格 §3.5 冻结由调用方串行化。 |
| O9 | 备份树内嵌套 symlink：顶层 symlink 已拒绝；已接受目录树内嵌套 symlink 不在列表侧二次标记 | **基本关闭**（M1）：复制期对目录内 symlink 显式拒绝，已接受树内不会含 symlink；列表侧不二次标记属边缘场景。 |
| O10 | `TempDir::keep()` 结果 `let _ =` 忽略：成功 detach 后 drop 不再清理暂存，结果忽略为良性 | **保留登记**（良性）。 |

补充：故障注入未覆盖 rename/sync/复制的系统级失败；失败清理依赖 tempfile drop 语义，仅以只读父目录/缺失/symlink 负向用例与成功往返间接覆盖；未在运行的 GUI 捕获真实备份目录/文件清单（规格 §5.3 残余风险）。

## 7. 给后续复核的审查要点

- **API 冻结一致性**：`BackupPolicy`/`BackupKind`/`BackupRecord`/`BackupError` 字段、方法签名、错误变体是否与 `backup.md` §2.2/§2.3/§2.4 逐字一致；有无多余公开类型/变体/字段；`BackupError` 是否满足 `Debug + Display + Error + Send + Sync + 'static`；`#[source]` 链是否保留。
- **路径安全**：空路径、`..` 组件、相对路径解析、父目录存在性、三类 symlink 拒绝、备份目录越界校验；自定义目录净化字符集是否恰好 `\ / : ?`；有无路径拼接越界/符号链接跟随。
- **轮转正确性**：`keep=0/1/2/3` 边界；深槽向浅槽移位方向；覆盖语义；超 `keep` 最旧槽丢弃；回退暂存先行失败时旧槽位/源不丢、无残留；不依赖 mtime；`MAX_KEEP` 上界四入口一致。
- **原子性与失败清理**：文件/目录恢复的临时条目目录、flush/sync_all/rename 顺序；失败路径是否保证原目标字节/目录树不变、暂存 `.tmp` 无残留；aside 交换路径回滚是否充分。
- **复制语义**：文件模式位保留；目录递归复制是否拒目录内 symlink（`symlink_metadata`）；空文件/空目录放行；目录内特殊文件（fifo/socket）是否被拒。
- **边界冻结**：读侧无 `backup` 引用；无 `_BAD.xml` 改名；不搜索备份目录；不读时钟/环境变量/主目录；无 `unsafe`；无新三方依赖；`Cargo.toml`/`Cargo.lock` 未变。
- **测试独立性**：tempdir 隔离、无固定路径/时钟/mtime 依赖；负向用例断言的错误变体与字段是否正确；33 个单测是否覆盖 §5.1 全部场景与 M1–M5 收口项。
- **写域隔离**：`git diff` 仅含 `backup.rs`、`lib.rs` 一行、`backup.md` v1.1 补充与 T2.5 三份文档；未触碰 ctb/ctd/crypt/multifile/ct-core/ct-format/ct-testkit/fixtures/脚本/状态文件。

## 8. 独立 C 复核结论（A0 回填）

- C 审查报告 `/tmp/ct-t25-c-review.md`：**PASS with minors**，无 BLOCKER/MAJOR；M1–M5 与 O1–O10 登记如上。本批次已在隔离工作树按 M1–M5 收口并复跑全部验收（33/125/10 exact 0 diff/`check.sh` 全绿）。

## 9. 独立 C 终轮复核（R2，A0 回填）

- **最终结论：PASS，可合并入 reimpl，无 BLOCKER/MAJOR/未关闭 MINOR**（reviewed `61a002b8..42000c95`，隔离 worktree `/tmp/ct-av-t25-r2`，报告 `/tmp/ct-t25-c-review-r2.md`；R1 `/tmp/ct-t25-c-review.md`）。
- 独立复跑（exit 0）：`cargo test -p ct-storage backup` **33 passed**；`ct-storage` **125 passed**（基线 92 + 33 无回归）；`compare` 10 exact/0 diff；`check.sh` 依赖守卫/unsafe/fmt/clippy `-D warnings`/workspace 测试全绿。
- M1–M5 全部关闭（静态核对 + 独立探针）：M1 `copy_recursive` 先 `reject_symlink` 再 `symlink_metadata`，symlink→文件/目录/悬空拒绝且不穿透、无残留；M2 槽位与目标 basename 严格绑定，异名/前缀碰撞槽位 `InvalidBackup`；M3 `MAX_KEEP=255` 四入口碰盘前校验、`keep=0` 合法不碰盘、256 拒绝不落盘；M4 文件 tempfile 复制→sync→原子 `persist`→成功后删源、目录临时目录复制→aside 交换回滚→成功后删源，只读目录轮转失败源/旧槽完好无残留；M5 `validate_is_existing_dir` 区分 parent/backup directory 文案正确。
- **规格 v1.1 变更 A0 正式接受**：`MAX_KEEP=255` 公开常量、四入口上界校验、恢复 basename 严格绑定均为 R1 MINOR 收口所需澄清；函数签名/字段/错误变体零变更、向后兼容。备注：超界复用 `InvalidPath` 且 `path` 字段为空、由 reason 承载，属规格 §3.3 授权。
- 剩余仅 OBS（不阻断）：O1 aside 掉电残余（POSIX 限制，T4.x 评估）、O2 不重解析（D4）、O4 净化子目录碰撞（上游继承）、O5 非 UTF-8 文件名缺口、O6 目录 size=条目数、O7 mtime 不保留、O8 并发/TOCTOU 调用方串行化、O10 `keep()` 忽略良性；O3/O9 已关闭。R2 新观察：N1 超界 `InvalidPath` 空 path 字段、N2 异名目标集成层同名落盘后 rename、N3 替换成功但源删除失败留重复副本（不丢数据）。
- 合并记录：`f2f243a0 merge: T2.5 backup and restore primitives`（reimpl；`lib.rs` 与 T2.6 `pub mod config;` 同位置冲突已同时保留 `backup`/`config`）；合并后集成复跑 `ct-storage` **158 passed**、10 fixtures compare `difference_count=0`、`scripts/check.sh` 全绿。

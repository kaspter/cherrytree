# Gate M2 记录（写路径波次）

- 时间/触发：2026-12-27（UTC+8）/ M2 最后一项 T2.4 经独立 C 审查通过并合并；A0 生成 Gate 记录并执行自动判定。**本记录为技术验收完成、待 AH/北仑人工确认；确认前不合并 `reimpl → RustCT`、不打 tag `m2`。**
- 任务状态：T2.1 done、T2.2 done、T2.3 done、T2.4 done、T2.5 done、T2.6 done（来源 `docs/rust/plan/status.json`；T2.4 本轮由 in_progress → done）。
- 跨切面修复：`fix-ctb-norm`（非计划任务卡，A0 授权的根因修复；代码 `e1f2c33f`、docs `dade1328`，merge reimpl `f9c05d77`；独立 C 审查 PASS with minors，报告 `/tmp/ct-fix-ctb-c-review.md`），关闭 T2.1 遗留 F-01/F-02 过渡桥接缺陷，未新增依赖/写域外改动。
- 自动检查：`bash scripts/gate.sh M2` 结果见 §5（提交后执行）；`status.json` 中 `gates.M2` 在人工确认前保持 `state=pending, approved_by=null`。

## 1. 逐任务验收矩阵

| 任务 | 交付摘要 | C 独立审查结论 | 关键命令（全部 `--offline --locked`） | exit | 报告 |
| --- | --- | --- | --- | --- | --- |
| T2.1 `.ctb` 写 | `ctb::save_ctb` + `CtbWriteError`；六表 DDL、`R=O+k`、四类图片、事务+原子 rename | PASS with minors（F-01/F-02 过渡项已由 `fix-ctb-norm` 撤销关闭） | `cargo test -p ct-storage ctb_write --offline --locked`；`bash scripts/check.sh` | 0 | `reports/T2.1.md`、`verify-T2.1.md`（含 §7 修复回填） |
| T2.2 `.ctd` 写 | `ctd::{render_ctd, save_ctd}` + `CtdWriteError`；C0 扫描/字段穷举/oracle 3 份导出零差异 | R1/R2/R3 复核后 **PASS**（无未关闭 MINOR/OBS only） | `cargo test -p ct-storage ctd_write --offline --locked`；oracle 导出互读 | 0 | `reports/T2.2.md`、`verify-T2.2.md` |
| T2.3 加密容器与多文件写 | `crypt::save_encrypted`（`.ctx/.ctz`）与 `multifile::save_multifile`；oracle 1.7.4 互读 exit 0、各 17 文件除 `index.html` title 外零差异 | **PASS with minors**（MINOR-1 双份 ctd 原语、MINOR-2 4 空格前缀，均登记不阻断） | `cargo test -p ct-storage --offline --locked`；oracle 1.7.4 `.ctx/.ctz/multifile` | 0 | `reports/T2.3.md`、`verify-T2.3.md` |
| T2.4 往返 harness/生成器/加固 | `ct-testkit roundtrip --all`、手写 SplitMix64 `splitmix64-v1`、9+1 fixture 矩阵、H-01/02/03 加固、property 100 例、compare 加固 | **PASS with minors**（0 BLOCKER/0 MAJOR/9 MINOR/7 OBS；M1/M6 已文档/注释清理） | 见 §2；`cargo run -p ct-testkit --offline --locked -- roundtrip --all` | 0 | `reports/T2.4.md`、`verify-T2.4.md` §7；C 报告 `/tmp/ct-t24-c-review.md` |
| T2.5 备份与恢复 | `ct_storage::backup`：`BackupPolicy`/`BackupKind`/`BackupRecord`/`create_backup/list_backups/rotate_backups/restore_backup`/`BackupError`；`MAX_KEEP=255` | R1 PASS with minors → B 收口 → R2 **PASS**（33 backup tests） | `cargo test -p ct-storage backup --offline --locked`；`check.sh` | 0 | `reports/T2.5.md`、`verify-T2.5.md` |
| T2.6 `config.cfg`/`print.cfg` 写 | `ct_storage::config::{KeyValueConfig, ConfigFile, PrintConfigFile, ConfigError}`；oracle 1.7.4 配置解析/HTML 导出 exit 0 | R1 PASS with minors（M1 MAJOR 收口）→ R2 **PASS**（33 config tests） | `cargo test -p ct-storage config --offline --locked`；oracle `XDG_CONFIG_HOME` | 0 | `reports/T2.6.md`、`verify-T2.6.md` |

## 2. M2 收口基线（A0 在 `reimpl` 最终工作树真实运行）

环境：Linux，`CARGO_NET_OFFLINE=true`，命令全部 `--offline --locked`。

| # | 命令 | exit | 实测结果 |
| --- | --- | --- | --- |
| 1 | `cargo test -p ct-storage --offline --locked` | 0 | **205 passed**（194 lib + 4 roundtrip + 7 negatives），0 failed |
| 2 | `cargo test -p ct-testkit --offline --locked` | 0 | **39 passed**（基线 17 + 新增 22），0 failed |
| 3 | `cargo run -q -p ct-testkit --offline --locked -- compare` | 0 | `fixture_count=10, exact=true, difference_count=0` |
| 4 | `cargo run -q -p ct-testkit --offline --locked -- roundtrip --all` | 0 | `passed=9, failed=0, excluded_count=1, exact=true, errors=[]`；property `passed=100, failed=0, generator="splitmix64-v1"`；`test_документ.ctx` exact/0 diff |
| 5 | `cargo run -q -p ct-testkit --offline --locked -- roundtrip --fixture test_папка` | 0 | passed / exact / 0 diff |
| 6 | `bash scripts/check.sh` | 0 | 依赖守卫、unsafe 守卫、fmt、clippy `-D warnings`、workspace 全量测试全绿；末行 `[check] all checks passed` |

- 独立 C 复跑补充：`compare --with-timestamps` 10/10 exact；默认 seed 三次输出字节一致；`--seed 0` 两次字节一致（nodes 350）、`--seed 42` 覆盖不同（nodes 336）；`--cases 200/1000` 分别 200/1000 通过（1000 例 nodes 3426）；`--cases 99/10001/0` 均 exit 1 并返回结构化 JSON；缺失路径/不支持扩展名/损坏 XML/格式不相容四类错误路径均输出 JSON、exit 1；N1/N3/N5 探针非空泛性经临时探针核验。
- 9+1 Fixture 矩阵（T2.4）：纳入 9 个（`7zr.ctz`、`MULTI_NODE_TEST_FIXTURE.ctd`、`mimetype_ctb.ctb`、`test_pdf_unicode_link.ctd`、`test_документ.ctb`、`test_документ.ctd`、`test_документ.ctx`、`test_документ.ctz`、`test_папка`）全部 passed/exact/0 diff；`SourCherry` 显式 excluded（KD-15 header-only fallback note，不静默 skip）。

## 3. 关键缺陷与根因关闭

- **F-01（T2.1 C 遗留）**：单 span 富文本写 `.ctb` 丢字、含 `& < > "` 命中 `Markup` 错误；根因是 T1.2 `ctb/read.rs` 过渡占位（未解析 `node.txt` markup）+ T2.1 `ctb/write.rs` 单 span 占位启发式。
- **F-02 / BLOCKER-B1（T2.4 暴露）**：`test_документ.ctx` 往返锚点 offset 二次加 `k`（6 条差异：grids 49→51、51→54；images 39→40、61→65、79→84、98→104）；根因是 reader 未归一化 raw offset，writer 仅按 `storage_kind == Ctb` 豁免逆变换与长度校验，跨来源 `.ctx`（`Ctx`）失效。
- **修复**（`fix-ctb-norm`，独立 C PASS with minors）：reader 富文本走 `parse_node_markup`（损坏 → `StorageError::Markup`）、锚点三表按 `(raw ASC, priority codebox→grid→image)` 稳定合并并 `O_k = R_k.saturating_sub(k)`、归一化后校验 `O_k <= text_len`、最终 O 稳定排序；writer 删除两处桥接，富文本一律 `render_node_markup`、锚点一律 `R_k = O_k + k` 并校验 `O <= char_len`。
- **T2.4 处置**：未删用例/未过滤差异/未改 provenance；仅将 3 个旧缺陷探针翻转为修复后断言（`137e2679..b01c069d`），历史行为留档于 `reports/verify-T2.4.md` §4；合并后 `roundtrip --all` exit 0。
- **T2.6 MAJOR M1**（string-list 磁盘重载先全局反转义再切分）由 B 修复并 R2 PASS 关闭；T2.5 M1–M5 由 B 修复并 R2 PASS 关闭；T2.2 R1/R2 MINOR 由 B 修复并 R3 PASS 关闭。

## 4. 已知差异复核（`docs/rust/spec/known-diffs.md`）

- 复核日期 2026-12-27，M2 Gate 前复核覆盖 T2.1–T2.6 + `fix-ctb-norm`（见该文件 §3）。
- M1 移交项：KD-01/02/16 写侧拒绝重复 id/空表；KD-05/06 按 core v1.0 冻结与往返豁免处理；KD-08 语义等价；KD-14 T2.5 显式备份 API（读路径仍不自动恢复）；KD-15 `SourCherry` 显式 excluded；KD-19 **已关闭**。
- 工具项：H-01/H-02/H-03 已关闭；H-04–H-08 保持原处置（不阻塞）。
- M2 新登记 MD-01–MD-09：F-01/F-02 已关闭；其余为接受的 OBS/后续硬化（负 offset 口径、表格片段良构解析、故障注入、multifile 双份原语/4 空格前缀、备份 aside 掉电窗口、R-9、T2.4 M2–M7/OBS、H-04–H-06）。
- 结论：**无阻断 M2 Gate 的已知差异；无 open blocker**。

## 5. Gate 自动判定与关联提交

- 关联提交（`reimpl`）：T2.1 merge `24dc82a4`、T2.2 merge `710a9b73`、T2.6 merge `5c7186b8`、T2.5 merge `f2f243a0`、T2.3 merge `854b5545`、fix-ctb-norm merge `f9c05d77`、T2.4 merge `c6e2bf87`；本 Gate 文档/status/known-diffs 回填提交 `cc47f380`（`docs(T2.4): record AV pass, merge and M2 gate preparation`），其后仅做本 §5 自动判定输出回填。
- `bash scripts/gate.sh M2`（干净工作树 @ `cc47f380` 后执行）→ **exit 0**：
  - `PASS M2: 6 个任务均 done 且检查通过`
  - `GATE M2: PASS`
- 人工确认：**AH/北仑已确认（2026-12-27）** —— 北仑明确回复「已明确放行 M2 Gate，请继续收口并进入 M3」，授权：更新 `status.json` `gates.M2 = passed / approved_by: AH`；合并 `reimpl → RustCT`；创建 annotated tag `m2` 并推送 `RustCT`/`m2`/`reimpl`；同步飞书在线文档；按计划启动 M3（T3.1–T3.6）。
- 结论：**PASS**（自动检查 exit 0 + AH/北仑人工确认）。按计划 §9/§16 执行 `reimpl → RustCT` 合并、annotated tag `m2` 与推送，随后启动 M3 波次；M3 完成后执行 M3 Gate 并待确认。
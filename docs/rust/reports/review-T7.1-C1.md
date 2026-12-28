# T7.1 发布审计 — M7 C1 独立审计报告（正确性 / 边界 / unsafe / 放水 / 写域）

- 审计日期：2026-12-28（+08:00）
- 审计人：C1（正确性/安全/放水复核）；C2 独立合规复跑与干净检出复核不在本报告范围
- 仓库：`/home/user/Doubao/chats/38461984709403650/cherrytree`，`reimpl @ a7a75605`（含 T7.1 提交 `00c97d55`）
- diff 范围：`7b5540c3..a7a75605`；T7.1 提交：`00c97d55`（docs(M7): record T7.1 release audit and archiving evidence）
- 审计方式：只读；未改仓库、未 commit/push/merge；未跑全量 workspace cargo（A0 最终 `check.sh` 进行中，日志 `/tmp/ct-m7-check.log`，未干预其进程）
- 规格基线：`docs/rust/spec/release-audit.md` v1.0、`acceptance.md` v1.0、`known-diffs.md` §4.1–§4.11、`scripts/check.sh`、`scripts/gate.sh`

## 1. 总结论

**结论：PASS with 文档级修订（不阻断 T7.1 汇编；0 BLOCKER / 0 MAJOR / 7 MINOR / 若干 OBS）。**

- 矩阵 15 行（L0×2、L1×3、L2×4、L3×1、L4×3、D2、S）与 `acceptance.md` 逐行覆盖；NOT VERIFIED 行均带阻塞事实与后续 owner，未把环境阻塞项包装成 PASS。
- 命令证据与 `/tmp/ct71-*.log` 实测计数一致：compare 10 fixtures exact/0 diff、roundtrip 100 property + 9 fixtures、selftest 8/8、ct-import 49、ct-export 69、bench 自测 9、smoke 10s 存活零残留；未发现编造退出码/计数。
- 写域干净：T7.1 提交仅 5 个 docs 文件；无 code/manifest/scripts/fixtures/status/known-diffs/decisions/blockers 改动；无 unsafe/no_mangle；12 首方 path、755 registry、0 git、0 patch 源。
- 发布边界合规：未声称 `m7` tag 已创建或 M7 已放行；`status.json` T7.1 仍 `in_progress`、`last_check=null`、`blocker=null`；M7 gate `pending / approved_by=null`。
- 需在 A0 合并前由 B 更正的是 4 处文档措辞/计数表述（MINOR 1–4）；依赖许可证全量闭包复核留 C2。

## 2. 审计范围与命令核对

### 2.1 提交与写域

- `git show --stat 00c97d55`：5 文件，全部在 spec §7.1 B 写域内：
  - `docs/rust/spec/release-audit.md`（§8 OBS 回填）
  - `docs/rust/plan/handoff/T7.1.md`
  - `docs/rust/reports/T7.1.md`、`release-audit.md`、`verify-T7.1.md`
- `git show 00c97d55 --name-only` 二次过滤：无 `crates/**`、`bench/**`、`xtask/**`、`Cargo.toml/lock`、`scripts/**`、fixtures、`status.json`、`known-diffs.md`、`decisions.md`、`blockers.md`。
- `git diff 7b5540c3..a7a75605 --stat`：区间内其余文件属 M6/T6.x 既有合并，非 T7.1 改动。
- 提交信息 subject/body 全英文 ✓。

### 2.2 门禁脚本（未改动，仅核对口径）

- `scripts/check.sh`：依赖守卫（gpui 仅 ct-editor/ct-ui；ct-core 禁 IO/GUI crate）→ unsafe 守卫（crate root `forbid(unsafe_code)` + 全 owned `.rs` 扫 `unsafe`/`no_mangle`）→ `fmt --all --check` → `clippy --workspace --all-targets -D warnings` → `cargo test --workspace`。
- `scripts/gate.sh`：status 全 done / 无 blocker / 报告存在 / `last_check.exit=0` / 无 open blocker / known-diffs 与 acceptance 存在 / git 干净 / `out/` 未跟踪 / 无 >1MB 非白名单文件。T7.1 未改任一守卫脚本。

## 3. 矩阵判定逐条核对（证据 vs 日志）

| 行 | 报告判定 | C1 核对 | 证据 |
| --- | --- | --- | --- |
| L0-a 完整 check.sh | PASS (equivalent coverage)，A0 final pending | **成立**：本批未复跑全量，引用 M6 AV 基线 964 passed / 0 failed / 65 targets（`gate-M6.md` §3）；未冒充已复跑。A0 最终一次尚待执行（审计时 `/tmp/ct-m7-check.log` 仍在 clippy/test 阶段，0 条 test result） | verify:35；gate-M6.md:31 |
| L0-b 无 unsafe/no_mangle/forbid 守卫 | PASS (equivalent coverage) | **成立**：C1 独立扫描 owned `.rs` 无 `unsafe` 块、无 `no_mangle`；12 个 root 均含 `#![forbid(unsafe_code)]`；命中的 `unsafe` 字样仅为错误串/测试断言 | 见 §5.1 |
| L1-a compare | PASS (direct) | **成立**：日志 10 fixtures，`exact:true`，`difference_count:0`，EXIT=0 | `/tmp/ct71-compare.log`；verify:37 |
| L1-b roundtrip --all | PASS (direct) | **基本成立**：property 100 cases/100 passed、seed 20261227；fixture 口径见 MINOR 4 | `/tmp/ct71-roundtrip.log`；verify:38 |
| L1-c 与原版互读 | NOT VERIFIED | **成立**：`scripts/oracle/` 仅 `build.sh`/`cherrytree.sh`；`ct-testkit` 无 `export-diff`；仓库 oracle 二进制 `ldd` 实测缺 13 个 GTK3/gtkmm 共享库（清单与报告一致） | verify:39；本侧 `ldd` 复核 13 条 |
| L2-a export-diff 0 差异 | NOT VERIFIED | **成立**：子命令/脚本均缺失；等价替代仅 ct-export 测试，oracle 规范化 diff 未做 | verify:40；spec §3.3 |
| L2-b 12 导入器 | PASS (direct, crate-test 通道) | **轻微偏宽，见 MINOR 2**：命令 `cargo test -p ct-import` 确实执行 exit 0、49 passed；但"与原文语义等价"维度无 oracle 佐证 | verify:41；日志 49 |
| L2-c CLI selftest | PASS (direct) | **成立**：8 项 ok（version/help/txt_export/html_export/encrypted/conflicts/password_failure/reproducible），`all 8 checks passed`，EXIT=0 | `/tmp/ct71-selftest.log`；verify:42 |
| L2-d 导出 TXT/HTML/PDF/对象 | PASS (direct, crate-test 通道) | **偏宽，见 MINOR 1**：验收通道 `export-diff` 不存在，ct-export 69 为等价替代证据；上游规范化 0-diff 仍 NOT VERIFIED | verify:43；日志 69 |
| L3-a replay --all | NOT VERIFIED | **成立**：`main.rs` 仅 `Compare`/`Roundtrip`，无 replay harness | verify:44；ct-testkit/src/main.rs:21-33 |
| L4-a 头less 冒烟 | PASS (direct) | **成立**：复跑 exit 0，存活 10s，`process alive after 10s: OK`；首轮 120s 冷编译超时 exit 124 已如实标注、未计入通过 | `/tmp/ct71-smoke2.log`；verify:45 |
| L4-b 只读渲染视觉走查 | ACCEPTED DEV（M4 在案）；本会话 NOT VERIFIED | **成立**：gate-M4 §3 截图 sha256 `62ed0327…4855d6`、1280×900、AH 批准记录在案；M5/M6 无新走查 | verify:46；gate-M4.md:23,46-47 |
| L4-c 可编辑交互冒烟 | NOT VERIFIED | **成立**：GPUI 实体挂载/事件/多选分页走查未做（KD-ED-10） | verify:47 |
| D2-a 性能 ≤1.20 基线 | NOT VERIFIED（ratio）；harness 自测 PASS (direct) | **成立**：bench 自测 9 passed；smoke 7 场景 baseline/ratio 全 N/A，未伪造比率；D2 阈值未放宽 | verify:48；`/tmp/ct71-bench-test.log`、`bench-smoke.log` |
| S-a 30 分钟长跑 | NOT VERIFIED | **成立**：smoke 钳制 1–60s；仓库无长跑 harness；仅单次 RSS VmHWM | verify:49 |

### 3.1 覆盖完备性

- `acceptance.md` 11 个验收行全部映射到 T7.1 矩阵（L0/L1×3/L2×3/L3/L4/性能/稳定），无遗漏行。
- 12 个导入器清单（HTML/TXT/MD/Tomboy/Zim/KeepNote/Mempad/IndentedList/Treepad/Leo/RedNotebook/NoteCase）与 `crates/ct-import/src/` 模块对应；`#[test]` 计数 49 与日志一致。

## 4. 证据真实性与放水核查

### 4.1 计数与退出码

- 日志计数复核：import 49 passed（16 个 test 二进制）、export 69 passed（2 个二进制）、bench 自测 9、selftest 8/8、compare 10、roundtrip property 100/fixture 9。均与 verify-T7.1 §1 表一致，未发现记忆值/估算值。
- 测试放水扫描：ct-import/ct-export/ct-testkit/ct-cli/bench 无 `#[ignore]`；无 `assert!(true)`/`assert_eq!(1,1)` 类空断言；oracle 字节比对为可选门，缺库时 `eprintln` 跳过，产品侧导出断言（文本包含节点名等）仍执行，未放松产品断言（`crates/ct-export/src/txt_tests.rs:348-349`，A0 修复记录 `6b7796c6`，known-diffs §4.11 末段）。
- 既有 `unused dependency` 警告（ct-import/ct-cli/ct-search/ct-format/sha2/rusqlite）为 manifest 既有项，非 T7.1 引入；本批写域禁止改 Cargo.toml，未在报告中伪装为 clippy 干净。

### 4.2 未执行命令未标 PASS

- 全量 `check.sh`、workspace 测试、oracle 互读、export-diff、replay、交互走查、性能比率、长跑均未在本批执行，报告一律 NOT VERIFIED 或 equivalent coverage，无越级 PASS。

## 5. 许可证与依赖审计（C1 侧可核对部分）

### 5.1 依赖拓扑

- `Cargo.lock`：767 packages = 755 registry crates.io + 12 workspace path；0 `git+` 源、0 patch（`[patch]` 缺失）。
- 工作区成员 12：ct-core/format/storage/export/import/search/cli/editor/ui/testkit、xtask、bench。
- 直接三方依赖 16 个，C1 从 registry 缓存 Cargo.toml 复核 license，与 verify §3.1 表一致：

| Crate | 版本 | 缓存 license | 报告表 | 核对 |
| --- | --- | --- | --- | --- |
| base64 | 0.23.1 | MIT OR Apache-2.0 | 同 | ✅ |
| bitflags | 2.13.2 | MIT OR Apache-2.0 | 同 | ✅ |
| clap | 4.6.10 | MIT OR Apache-2.0 | 同 | ✅ |
| gpui-kit | 0.10.0 | Apache-2.0 | Apache-2.0 | ✅ |
| gpui-rich | 0.1.0-pre.3 | Apache-2.0 OR MIT | Apache-2.0 OR MIT | ✅ |
| png | 0.18.1 | MIT OR Apache-2.0 | 同 | ✅ |
| printpdf | 0.14.0 | MIT AND BSD-3-Clause | 同 | ✅ |
| quick-xml | 0.43.0 | MIT | 同 | ✅ |
| rusqlite | 0.44.0 | MIT | 同 | ✅（bundled SQLite 为 Blessing/public domain，libsqlite3-sys 0.41.0 字段 MIT） |
| serde | 1.0.230 | MIT OR Apache-2.0 | 同 | ✅ |
| serde_json | 1.0.157 | MIT OR Apache-2.0 | 同 | ✅ |
| sevenz-rust2 | 0.30.0 | Apache-2.0 | 同 | ✅ |
| sha2 | 0.11.3 | MIT OR Apache-2.0 | 同 | ✅ |
| tempfile | 3.27.0 | MIT OR Apache-2.0 | 同 | ✅ |
| thiserror | 2.0.24 | MIT OR Apache-2.0 | 同 | ✅ |
| tracing | 0.1.45 | MIT | 同 | ✅ |

- 7 个标记传递包 license 与 verify §3.2 一致：cbindgen 0.28.0 / dwrote 0.11.5 / option-ext 0.2.0 = MPL-2.0；r-efi 5.3.0/7.2.0 = MIT OR Apache-2.0 OR LGPL-2.1-or-later；ryu 1.0.23 = Apache-2.0 OR BSL-1.0；self_cell 1.3.0 = Apache-2.0 OR GPL-2.0-only。registry 缓存全集另扫未见未列出的 AGPL/SSPL/standalone LGPL/GPL/MPL。
- 待 C2 复核：完整 755 闭包的 license 字段是否全部有值、是否存在缓存未编译包携带未知/copyleft 许可；发货 Linux 链接路径是否按宽松选项取许可（MPL-2.0 为文件级弱 copyleft；self_cell 的 GPL-2.0-only 选项不得选用）。

### 5.2 根许可证一致性

- 仓库根无 `LICENSE`/`COPYING`（实测 `ls LICENSE* COPYING*` 无命中）；`packaging/deb/copyright` 登记 2009-2025 Giuseppe Penone、Evgenii Gurianov，GPL-3.0-or-later；workspace `package.license = GPL-3.0-or-later`。发现项已如实登记（OBS-01），补救归 A0/AH，T7.1 未写许可证文件 ✓。

### 5.3 M6 依赖边界

- spec §4.1.4 / verify §3.3 称 "ct-bench 零三方依赖"；实测 `bench/Cargo.toml:17` 依赖 `serde_json`（既有 workspace 直接依赖，非 M6 新引入）。准确表述应为"无新引入三方 crate；bench 复用既有 serde_json"，见 MINOR 3。
- ct-ui → ct-import/ct-export 为内部 path 依赖；M6 未新增 registry crate。

## 6. 发布说明与归档边界

- `release-audit.md` §7.2 列 5 类 AH 待签字项：性能基线接受、打包清单（debug 降级/真机 dpkg -i/release 重打包）、环境阻塞验收行接受或补测、许可证标记包发货选项、根许可证文件补救 —— 完整。
- §8.3 归档声明：M0–M6 Gate/AH 记录可追溯；M7 保持 pending，待 A0 最终 AV、C1/C2 复核、AH 签字后由 A0 出 `gate-M7.md` 并执行合并/tag。报告无 "m7 tag 已创建 / M7 已放行" 字样（grep 仅命中否定句与 handoff 边界说明）。
- 打包 caveat：deb 路径 `out/cherrytree_0.1.0_amd64.deb`、113,535,426 B、sha256 `4d4d7541…957c73`，与 T6.7 `delivery.md` §5 一致；debug 未 strip、干净容器安装 NOT VERIFIED 均已注明。
- KD 索引指向 `known-diffs.md` §4.1–§4.11，章节齐全；release-audit §5 引用的 KD 段号（4.1/4.2/4.3/4.4/4.5/4.7/4.9/4.10/4.11）在 known-diffs 中存在。

## 7. 发现清单

### 7.1 BLOCKER
无。

### 7.2 MAJOR
无。

### 7.3 MINOR（建议 A0 合并前 B 更正文档措辞；不改代码）

| # | 级别 | 发现 | 证据 | 建议 |
| --- | --- | --- | --- | --- |
| 1 | MINOR | **L2-d 判级偏宽**：spec §3.3 基线为 PASS (equivalent coverage)，verify 标 "PASS (direct, crate-test 通道)"。验收通道 `export-diff` 不存在，ct-export 69 是替代证据；上游规范化 0-diff 仍 NOT VERIFIED。按 spec §2.2 定义，替代通道只能给 equivalent coverage | verify-T7.1.md:43；spec §3.3 L2-d；acceptance.md:11 | 恢复 equivalent coverage 标注，或拆分"crate 测试 direct 通过"与"oracle 等价 NOT VERIFIED"两个维度 |
| 2 | MINOR | **L2-b 判级轻微偏宽**：`cargo test -p ct-import` 确已执行 exit 0，但验收阈值"与原文语义等价"无 oracle 佐证；报告未区分"内部语义测试通过"与"上游等价未证" | verify:41；spec §3.3 L2-b | 同 MINOR 1，补充等价维度仍依赖 oracle 通道的说明 |
| 3 | MINOR | **bench "零三方依赖"表述不准**：`bench/Cargo.toml:17` 依赖 serde_json（既有直接依赖）；报告/规格基线称 ct-bench 零三方依赖 | bench/Cargo.toml:17；verify §3.3；spec §4.1.4 | 改为"无新引入三方 crate；bench 复用既有 serde_json" |
| 4 | MINOR | **roundtrip fixture 计数措辞**：verify 称 "9 fixtures passed, exact true"；日志实为 8 passed exact + 1 excluded（`SourCherry`，KD-15 header-only fallback，exact=false，note 已记） | `/tmp/ct71-roundtrip.log`；verify:21 | 更正为 "8 passed exact + 1 excluded (KD-15)"，避免误读 9 个全 exact |
| 5 | MINOR | **oracle 状态两处口径不一致**：bench-smoke `baseline_note` 称 "oracle binary missing in worktree"，而仓库内 `out/oracle-src/build/cherrytree` 存在、仅 ldd 缺 13 库；harness 按 B worktree 路径判定。不改变 N/A 结论 | verify:26 vs verify:39；`/tmp/ct71-bench-smoke.log` | 统一为"二进制存在但运行库缺失，不可用"，并注明 harness 路径依赖 |
| 6 | MINOR | **未采用 workspace 依赖未列全**：`tracing-subscriber 0.3.24` 与 chrono 基线条目在 workspace manifest 中但未被成员使用；verify §3.1 未采用清单仅提 chrono | Cargo.toml workspace deps；verify:79 | 在"未采用"说明中补齐 tracing-subscriber，避免后续误判为直接依赖 |
| 7 | MINOR | **全量 license 闭包未由 C1 独立复核**：OBS-02 "755 个 license 字段均有值、无元数据缺口" 依赖 cargo metadata 全量结果；C1 仅从 registry 缓存部分核对（16 直接 + 7 标记包），缓存未编译包未覆盖 | verify:95；spec §4.1.2 | 留 C2 干净检出跑 `cargo metadata` 全量复核；未知许可清单一并落表 |

### 7.4 OBS / 待 AH 决策（非 T7.1 代码阻断）

- OBS-01：根 LICENSE/COPYING 缺失，补救方式（补 GPL-3.0 全文或 COPYING 链接）与版权人登记核对归 A0/AH。
- OBS-03：7 个 MPL/LGPL/GPL/BSL 标记包，C2/A0 需确认 Linux 发货链接路径按宽松选项；self_cell GPL-2.0-only 选项、r-efi LGPL 选项、ryu BSL 选项均不得选用。
- 环境阻塞验收行（L1-c、L2-a、L3-a、L4-c、D2-a ratio、S-a）：已带阻塞事实与 owner；属放行前必须由 AH 显式接受（记入 known-diff）或补测的开放缺口，不属 T7.1 代码 BLOCKER。
- KD-PKG-01/02：debug 未 strip 降级包、干净容器阻塞、soname 映射/changelog/desktop Exec/i18n 范围，待真实 Debian/Ubuntu 环境复验。
- 性能：KD-PERF-01/02，D2 ×1.20 阈值未放宽；GTK 栈/干净容器就绪后现场补测基线与比率。

## 8. 是否阻断 M7 Gate

- **不阻断 T7.1 汇编**：0 BLOCKER / 0 MAJOR。
- MINOR 1–4 为报告措辞/计数口径，建议 A0 合并前由 B 就地更正（文档层，无需返工代码）；MINOR 5–7 记录待 C2/A0 闭环。
- M7 Gate 放行仍以三项前置为准：A0 最终一次完整 `check.sh`（964 基线需在当前树复现）、C2 干净检出独立复跑与许可证闭包复核、AH 对 §7.4 开放缺口与 release-audit §7.2 清单签字；`gate-M7.md` 由 A0 产出，tag/合并/推送为 A0/AH 动作。

## 9. 审计方法与未执行项

- 已执行：`git show/diff/name-only` 核对写域；独立扫描 unsafe/no_mangle/forbid；读取并比对 9 份 T7.1 文档、acceptance.md、known-diffs §4.1–§4.11、check.sh、gate.sh；解析 `/tmp/ct71-*.log` 计数；`Cargo.lock` 源类型统计；registry 缓存 Cargo.toml license 复核；`ldd` oracle 缺库复核；`status.json`/gate 状态读取。
- 未执行（按边界与 A0 占用）：`cargo test --workspace` / 全量 check.sh；干净检出复跑 §5.2 命令 1–8；`cargo metadata` 全量 license 闭包；GUI 长跑/交互走查；真机 deb 安装。
- 未修改任何仓库文件；未启动常驻 GUI/后台进程；未干预 `/tmp/ct-m7-check.log` 对应 A0 进程。

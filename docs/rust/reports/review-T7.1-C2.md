# T7.1 发布审计与归档 — C2 独立合规与复跑审计报告

- 审查角色：C2（独立合规 / 证据等级 / 许可证兼容 / 依赖与门禁绕过）
- 只读 worktree：`/tmp/ct-T71-c2`，detached HEAD `a7a75605`
- diff 范围：`7b5540c3..a7a75605`；提交 `485d80ab` 对应 docs 汇编（B 提交）、`00c97d55` docs；merge `a7a75605`
- 基线：`7b5540c3`（含 M6 最终 AV 修复）；规格 `docs/rust/spec/release-audit.md` v1.0
- 审查日期：2026-12-28（Asia/Shanghai）；环境：离线 registry、`CARGO_BUILD_JOBS=1`、共享 target、`RUSTFLAGS=-L /tmp/ct-ui-lib`（已恢复）
- 约束遵守：未改仓库、未 commit/push/merge、未杀他人 cargo、未启孤儿 GUI；仅本报告落盘。

## 0. 结论

**PASS with minors（T7.1 审计文档汇编本身通过 C2 复核；不构成 M7 放行或 `m7` tag 声明）。**

- 复跑 8 条命令中 7 条在 C2 独立复现 exit 0，计数与 B 记录逐项一致；头less 冒烟经第三轮（240s 外层）exit 0、零残留。
- 依赖枚举独立复核：767 packages = 12 首方 path + 755 registry，**0 git 源、0 补丁源**；直接三方 16 个全部宽松许可；传递闭包 7 个标记包按 Linux 实际链接路径逐项判定，无 AGPL/SSPL、无第三方强 copyleft 入图。
- 写域干净：T7.1 两提交仅 5 个 docs 文件，未改 Cargo/Cargo.lock/scripts/测试/fixtures/status/known-diffs/decisions/blockers；门禁脚本未被绕过；报告未提前声明放行。
- 未发现 BLOCKER。1 项 MAJOR（根许可证文件缺失，GA 前必须补救，AH 决策项）、5 项 MINOR（见 §5）；NOT VERIFIED 行均如实标注阻塞事实与 owner，未拔高为 direct PASS。

> M7 Gate 仍前置：A0 最终完整 `check.sh` 一次 + §7 AH 签字项全部确认。C2 结论不替代 A0 final AV 与 AH 放行。

## 1. 命令复跑记录（C2 独立）

环境前置：`source scripts/m4-env.sh`；cargo 经 `flock /tmp/ct-cargo.lock timeout 2400s`、`--offline --locked`，一次一条；日志留存 `/tmp/ct-t71-c2-*.log`。

| # | 命令 | C2 exit | C2 结果 | B 记录 | 一致性 |
| --- | --- | --- | --- | --- | --- |
| 1 | `cargo run -q -p ct-testkit --offline --locked -- compare` | 0 | 10 fixtures，`exact: true`，`difference_count: 0`（ctb/ctd/ctx/ctz/multifile 全覆盖） | 10 fixtures exact / 0 diff | ✅ 一致 |
| 2 | `cargo run -q -p ct-testkit --offline --locked -- roundtrip --all` | 0 | property 100 cases（seed 20261227，splitmix64-v1）100/0；fixture 9 passed / 0 failed，`errors: []` | 100 property + 9 fixtures 0 failed | ✅ 一致 |
| 3 | `cargo run -q -p ct-cli --offline --locked -- selftest` | 0 | 8/8 checks passed（version/help/txt/html/encrypted/conflicts/password_failure/reproducible） | 8/8 | ✅ 一致 |
| 4 | `cargo test -p ct-import --offline --locked` | 0 | **49 passed / 0 failed**（16 suites） | 49 passed / 0 failed | ✅ 一致 |
| 5 | `cargo test -p ct-export --offline --locked` | 0 | **69 passed / 0 failed**（24.03s；可选 oracle 字节比对按 6b7796c6 ldd 预检跳过） | 69 passed / 0 failed | ✅ 一致 |
| 6 | `cargo test -p ct-bench --offline --locked` | 0 | **9 passed / 0 failed**（harness 自测） | 9 passed | ✅ 一致 |
| 7 | `cargo run -q -p ct-bench --offline --locked -- --smoke` | 0 | 7 场景（200 节点，N=3）baseline/ratio/verdict 全部 `N/A`，基线缺失原因 `oracle binary missing in worktree` | 7 场景 N/A，无 ratio | ✅ 一致 |
| 8 | `CT_UI_SMOKE_SECONDS=10 timeout 240s bash crates/ct-ui/scripts/smoke.sh` | 0 | 编译 2m44s，`process alive after 10s: OK`；结束后 `pgrep -x ct-ui`/`Xvfb` 无残留；应用日志/Xvfb 日志无崩溃记录 | 存活 10s，零残留 | ✅ 一致 |

### 1.1 复跑备注（非应用缺陷）

- 命令 8 首轮/次轮按任务口径 `timeout 120s` 外层，冷编译+链接阶段被中止 exit 124（C2 实测 ct-ui debug 链接共 164s）；第三轮 240s 外层 exit 0。与 B 首轮 124 同因（冷编译占用），非应用早退。**运营建议**：smoke 外层超时 ≥240s（见 m-5）。
- 命令 4/5/3 日志出现 `unused dependency` manifest 告警（ct-format/rusqlite/sha2/ct-import/ct-search path 依赖），属既有基线状态（T6.2 边界未收敛），非 T7.1 引入，不阻断。
- 命令 2 中 fixture `SourCherry` `exact: false`，note `KD-15 header-only fallback, not roundtrippable`，`excluded_count: 1`，status passed、error null；顶层 `exact: true`。属已登记接受偏差，见 m-4。

### 1.2 未在 C2 复现的 B 结论（环境阻塞项，依赖记录核对）

| 项 | B/记录口径 | C2 复核方式 | 结论 |
| --- | --- | --- | --- |
| `scripts/oracle/export_check.sh` 缺失 | verify §2 L1-c | `ls scripts/oracle/` 仅 `build.sh`、`cherrytree.sh` | ✅ 独立确认缺失 |
| `ct-testkit` 无 `export-diff`/`replay` | verify §2 L2-a/L3-a | `crates/ct-testkit/src/main.rs` 子命令仅 `Compare`/`Roundtrip` | ✅ 独立确认缺失 |
| oracle 二进制缺 13 个 GTK3/gtkmm 库、exit 127 | KD-PERF-01 / verify §2 | C2 worktree `out/oracle-src/build/cherrytree` 不存在，无法重跑 `ldd` | ⚠️ 未独立复现，沿用 B/KD 记录（m-3） |
| smoke 时长钳制 1–60s、无 30 分钟长跑脚本 | verify §2 S-a | 通读 `smoke.sh`：`CT_UI_SMOKE_SECONDS` clamp 1..60；仓库无长跑 harness | ✅ 独立确认 |

## 2. 依赖与许可证审计（C2 独立）

### 2.1 枚举复核（`cargo metadata --offline --format-version 1`，exit 0）

| 项 | C2 实测 | B 记录 | 一致 |
| --- | --- | --- | --- |
| 总包数 | 767 | 767 | ✅ |
| 首方 path 成员 | 12（ct-bench/ct-cli/ct-core/ct-editor/ct-export/ct-format/ct-import/ct-search/ct-storage/ct-testkit/ct-ui/xtask） | 12 | ✅ |
| registry | 755 | 755 | ✅ |
| git 源 | 0 | 0 | ✅ |
| 补丁源 | 0 | 0 | ✅ |
| license 字段缺失 | 0 | 0 | ✅ |
| AGPL/SSPL | 0 | 0 | ✅ |

`Cargo.toml`/`Cargo.lock` 相对基线 `7b5540c3` **零 diff**；本批未引入新三方 crate。

### 2.2 直接三方依赖 16 个（与 B §3.1 表逐项核对）

| Crate | 版本 | License（metadata） | 兼容判定 |
| --- | --- | --- | --- |
| base64 | 0.23.1 | MIT OR Apache-2.0 | 兼容（宽松） |
| bitflags | 2.13.2 | MIT/Apache-2.0 | 兼容（宽松） |
| clap | 4.6.10 | MIT OR Apache-2.0 | 兼容（宽松） |
| gpui-kit | 0.10.0 | Apache-2.0 | 兼容（宽松） |
| gpui-rich | 0.1.0-pre.3 | Apache-2.0 OR MIT | 兼容（宽松） |
| png | 0.18.1 | MIT OR Apache-2.0 | 兼容（宽松） |
| printpdf | 0.14.0 | MIT AND BSD-3-Clause | 兼容（宽松） |
| quick-xml | 0.43.0 | MIT | 兼容（宽松） |
| rusqlite | 0.44.0 | MIT | 兼容（宽松） |
| serde | 1.0.230 | MIT OR Apache-2.0 | 兼容（宽松） |
| serde_json | 1.0.157 | MIT OR Apache-2.0 | 兼容（宽松） |
| sevenz-rust2 | 0.30.0 | Apache-2.0 | 兼容（宽松） |
| sha2 | 0.11.3 | MIT OR Apache-2.0 | 兼容（宽松） |
| tempfile | 3.27.0 | MIT OR Apache-2.0 | 兼容（宽松） |
| thiserror | 2.0.24 | MIT OR Apache-2.0 | 兼容（宽松） |
| tracing | 0.1.45 | MIT | 兼容（宽松） |

16 个全部宽松许可，与 GPL-3.0-or-later 兼容；无 copyleft 选项。

### 2.3 传递闭包 7 个标记包（上游 manifest 表达式 + 实际 Linux 链接路径）

| Crate | 版本 | 上游 license 表达式 | 反向链 / target 门控 | Linux 发货路径判定 | 兼容结论 |
| --- | --- | --- | --- | --- | --- |
| cbindgen | 0.28.0 | MPL-2.0 | `gpui-pre-apple` build-dep，`cfg(any(target_os="macos",target_os="ios"))` | **不在 Linux 构建图**（目标门控关闭） | 无 Linux 链接义务 |
| dwrote | 0.11.5 | MPL-2.0 | `zed-font-kit`，`cfg(target_family="windows")` | **不在 Linux 图**（Windows 门控关闭） | 无 Linux 链接义务 |
| option-ext | 0.2.0 | MPL-2.0 | `dirs-sys → dirs → zed-font-kit`，无条件依赖 | **在 Linux 运行时图** | MPL-2.0 文件级弱 copyleft，与 GPL-3.0-or-later 可组合；保留 MPL 源码声明与文件级源码可得义务 |
| r-efi | 5.3.0 | MIT OR Apache-2.0 OR LGPL-2.1-or-later | `getrandom`，`cfg(all(target_os="uefi", backend="efi_rng"))` | **不在 Linux 图**（UEFI 门控关闭）；即使入图可取 MIT/Apache 选项 | 兼容（宽松选项） |
| r-efi | 7.2.0 | MIT OR Apache-2.0 OR LGPL-2.1-or-later | 同上 | **不在 Linux 图** | 兼容（宽松选项） |
| ryu | 1.0.23 | Apache-2.0 OR BSL-1.0 | `serde_urlencoded`（运行时）；`zmij` dev-dep | 在 Linux 运行时图 | 两选项均宽松（见 m-1：BSL-1.0 = Boost-1.0，OSI 认可）；GPL-3.0 兼容 |
| self_cell | 1.3.0 | Apache-2.0 OR GPL-2.0-only | `cosmic-text`（运行时，gpui 文本栈）；`rusqlite` dev-dep | 在 Linux 运行时图 | **按 Apache-2.0 选项发货**；GPL-2.0-only 单向不兼容 GPL-3.0，不得选用该选项 |

补充核查：
- 12 个 `GPL-3.0-or-later` 包即 12 个首方 workspace 成员自身，非第三方。
- 无第三方 GPL-3.0-only / GPL-2.0-only / AGPL / SSPL 无条件入图。
- `self_cell` 上游包内同时含 `LICENSE-APACHE` 与 `LICENSE-GPLv2`；`ryu` 含 `LICENSE-APACHE` 与 `LICENSE-BOOST`，双许可属实。

### 2.4 根许可证与 deb copyright 一致性

- 仓库根：**无 `LICENSE`/`COPYING`**（`ls LICENSE* COPYING*` 无命中）。
- `workspace.package.license = "GPL-3.0-or-later"`；`packaging/deb/copyright` 登记上游版权人 `2009-2025 Giuseppe Penone`、`Evgenii Gurianov`，License GPL-3.0-or-later。
- 判定：根许可证文件缺失为 GA 分发前必须补救项（M-1）；deb copyright 版权人登记缺 Rust 重实现作者行（m-2）。

## 3. 证据等级与矩阵判定复核（spec §2.2 / acceptance.md）

| 行 | B 判定 | C2 复核 | 备注 |
| --- | --- | --- | --- |
| L0-a 完整 `check.sh` | PASS (equivalent coverage)，A0 final pending | 接受该口径 | C2 按任务边界未跑 workspace 全量；M6 基线 964 passed 记录在案；最终一次由 A0 执行 |
| L0-b 无 unsafe/no_mangle/root forbid | PASS (equivalent coverage) | 接受 | `check.sh`/`gate.sh` 脚本本批未改；workspace `unsafe_code="forbid"` 保留 |
| L1-a compare | PASS (direct) | **PASS (direct)**，C2 复现 exit 0 / 0 diff | — |
| L1-b roundtrip | PASS (direct) | **PASS (direct)**，100 property + 9 fixtures 0 failed | — |
| L1-c oracle 互读 | NOT VERIFIED | **NOT VERIFIED**（阻塞事实成立：脚本缺失、二进制缺库） | 未拔高为 PASS |
| L2-a export-diff 0 差异 | NOT VERIFIED | **NOT VERIFIED**（子命令/脚本缺失） | 等价覆盖：ct-export 69 passed |
| L2-b 12 导入器 | PASS (direct, crate-test) | **PASS (direct)**，49/0 | — |
| L2-c CLI selftest | PASS (direct) | **PASS (direct)**，8/8 | — |
| L2-d 导出 TXT/HTML/PDF/对象 | PASS (direct, crate-test) | **PASS (direct)**，69/0 | — |
| L3-a replay --all | NOT VERIFIED | **NOT VERIFIED**（无 replay 子命令/harness） | — |
| L4-a 头less 启动冒烟 | PASS (direct) | **PASS (direct)**，第三轮 exit 0 / 零残留 | — |
| L4-b 只读渲染视觉走查 | ACCEPTED DEV（M4 截图在案）；本会话 NOT VERIFIED | 接受 | KD-RO-01..12；预发布补一次 X 会话走查 |
| L4-c 可编辑交互冒烟 | NOT VERIFIED | **NOT VERIFIED**（KD-ED-10） | — |
| D2-a 性能基线 ×1.20 | NOT VERIFIED（ratio）；harness 自测 PASS | **NOT VERIFIED（ratio）**，自测 9/0；7 场景 N/A | 阈值未放宽 |
| S-a 30 分钟长跑 | NOT VERIFIED | **NOT VERIFIED**（smoke 钳制 60s，无长跑 harness） | — |

证据协议合规：每条结论带命令/退出码/出处；未执行命令未记 PASS；数字来自实际输出；NOT VERIFIED 行均带阻塞事实与 owner；ACCEPTED DEV 行带 KD id 与接受 Gate。

## 4. 写域与门禁绕过核查

- diff `7b5540c3..HEAD` 仅 5 个 docs 文件：`spec/release-audit.md`（§8.1 OBS 回填）、`reports/release-audit.md`、`reports/verify-T7.1.md`、`reports/T7.1.md`、`plan/handoff/T7.1.md`。
- 零改动：`crates/`、`bench/`、`xtask/`、`Cargo.toml`、`Cargo.lock`、`scripts/`、测试/fixtures、`status.json`、`known-diffs.md`、`decisions.md`、`blockers.md`。
- 门禁守卫：`check.sh`（依赖守卫/unsafe 守卫/fmt/clippy/test）、`gate.sh`（status/报告/大文件/out 跟踪/git 干净）未被修改；`git ls-files out` 为空；非白名单无 >1 MB 入库文件；工作树干净。
- `status.json` T7.1 条目 `state=in_progress`、`last_check=null`、`blocker=null`：B 未手工放行，符合写域；A0 最终 AV 后回填。
- 无 open blocker（`blockers.md` 无 `[BLOCKER]` 条目）。
- 报告口径：`release-audit.md` §0/§7.2 明确“不构成 M7 放行或 `m7` tag 已创建的声明”；未提前写 tag/放行结论。
- 提交信息 subject/body 全英文；合并提交 `Merge T7.1 release audit`。

## 5. 发现分级

### 5.1 BLOCKER（阻断 T7.1 汇编 / C2 不予放行）

无。

### 5.2 MAJOR（GA / M7 放行前必须闭环；非 T7.1 代码改动项）

- **M-1 根许可证文件缺失**：仓库根无 `LICENSE`/`COPYING`，与 spec §4.3“根许可证与 deb copyright 一致性”及 GPL-3.0-or-later 分发义务不符。当前 v0.1.0 为 dev/未优化候选、尚未对外分发，故不阻断 T7.1 审计文档汇编；但 M7 Gate / 任何对外打包发布前必须补 GPL-3.0 全文或 `COPYING` 链接，并核对版权人登记。归 A0/AH 决策（release-audit §7.2 第 5 项、OBS-01）。

### 5.3 MINOR（非阻断，建议后续迭代）

- **m-1 ryu 许可证标注纠错**：B verify §3.2 将 `BSL-1.0` 记为“非 OSI 开放，勿选用”。实测上游包内为 `LICENSE-BOOST`，SPDX `BSL-1.0` = Boost Software License 1.0（OSI 认可宽松许可），与 `Apache-2.0 OR BSL-1.0` 两选项均宽松、GPL-3.0 兼容。建议更正措辞，避免把 Boost 误记为 Business Source License。
- **m-2 deb copyright 版权人不全**：`packaging/deb/copyright` 仅登记上游 C++ 作者，缺 Rust 重实现作者行；`Files: *`  blanket 归属建议在打包迭代中拆分（KD-PKG-02 同批跟进）。
- **m-3 oracle 缺库 exit 127 未在 C2 独立复现**：C2 worktree 无 oracle 二进制，13 个 GTK3/gtkmm 库缺失结论沿用 B/KD-PERF-01 记录；环境补齐后应现场重跑 `ldd` + 启动确认。
- **m-4 roundtrip 非 exact 夹具备注**：`SourCherry`（KD-15 header-only fallback）per-fixture `exact: false`；发布矩阵表述应注明“1 个已登记夹具不可往返”，避免读作 9/9 全 exact。
- **m-5 smoke 外层超时口径**：冷 ct-ui debug 链接在 C2 实测约 164s，`timeout 120s` 必然 exit 124；建议 smoke 门禁外层 ≥240s（与 B 复跑口径一致），避免把冷编译超时误记为应用早退。

### 5.4 OBS / 环境阻塞（spec 合规登记，非缺陷）

- OBS-01 根 LICENSE/COPYING 缺失（M-1）；OBS-02 无 license 元数据缺口；OBS-03 7 标记包发货选项见 §2.3；OBS-04 `export-diff`/`replay` 通道缺口。
- NOT VERIFIED：L1-c / L2-a / L3-a / L4-c / D2-a ratio / S-a 30 分钟长跑；阻塞事实与 owner 见 `release-audit.md` §4.2。
- 等价覆盖：L0-a 引 M6 AV 基线；L4-b 引 M4 AH 批准走查；L2-a/L2-b 引 crate 测试。

## 6. AH 待签字项完整性复核（release-audit §7.2）

C2 核对 5 项均在报告中列明、无遗漏：

1. 接受性能四场景基线/比率 N/A 如实记录，D2 ×1.20 阈值不放宽，待 GTK 栈/干净容器就绪补测。
2. 接受 debug 未 strip 降级产物，安排真实 Debian/Ubuntu `dpkg -i` 与 release 重打包复验。
3. 接受 oracle 互读/export-diff、replay、交互走查、30 分钟长跑等 NOT VERIFIED 行以现有 crate 测试/等价覆盖作为 v1 放行证据，或列入后续补测计划。
4. 确认 7 个 MPL/LGPL/GPL/BSL(Boost) 选项许可包在实际 Linux 发货路径按宽松选项链接（C2 §2.3 结论随本报告归档）。
5. 补根目录 `LICENSE`/`COPYING` 并核对版权人登记（M-1）。

> 上述签字完成、A0 跑完最终完整 `check.sh` 且 `gate.sh M7` PASS 之前，不得声明 M7 放行或创建 `m7` tag。

## 7. 审计遗留与边界

- C2 未运行 `cargo test --workspace` / 完整 `check.sh`（A0 最终 AV 职责）；未做视觉/交互走查；未验证干净容器安装（沙箱无 docker/podman）。
- 性能比率、oracle 互读、export-diff、replay、长跑均受环境阻塞，结论与 B 记录一致，未做估算或伪造数值。
- 本报告不替代 C1 正确性/unsafe/测试放水复核；C2 范围为合规、证据等级、许可证、依赖与门禁边界。
- 日志：`/tmp/ct-t71-c2-compare.log`、`roundtrip.log`、`selftest.log`、`import.log`、`export.log`、`benchtest.log`、`benchsmoke.log`、`smoke.log`/`smoke2.log`（124）/`smoke3.log`（exit 0）、`/tmp/ct-t71-meta.json`。
